//! The project file explorer. Only opened folders are read, off the UI
//! thread; a file pressed shows beside the tree, read off the UI thread
//! too, and its divider moves. Each file and folder is marked with what
//! Git says of it, in the project's repository and in any repository nested
//! in it whose folder is opened.
//!
//! The files shown are in panes (`crate::panes`): a press shows a file in
//! the pane used last, and a file's menu, which the pointer's other button
//! opens, shows it in a new pane to the right of that one or under it, so
//! several are read side by side. How the tree lists the files and how one
//! shows is the person's to choose, in the settings
//! (`preferences::Explorer`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Div, ElementId, Entity, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div,
    prelude::FluentBuilder as _,
};
use ui::{
    ActiveTheme as _, Button, CodeView, CodeViewState, ContextMenu, Icon, IconName, MenuItem,
    PanelSize, Resizable, ResizablePanel, Scrollbar, Sizable as _, Spinner, ThemeColors, h_flex,
    rems_from_px, v_flex,
};

use super::panel::{Read, centered, message};
use super::{Workspace, WorkspaceEvent};
use crate::file_tree::{self, Entry, Kind};
use crate::git::{self, FileStatus};
use crate::panes::{Layout, Node, PaneId, Side};
use crate::preferences::{Beside, Opens};

/// The tree's width beside the files shown, in pixels at the interface's
/// own size, and the least and most it can be dragged to; and its height
/// over them, when they show below it.
const TREE_WIDTH: f32 = 200.;
const TREE_MIN_WIDTH: f32 = 120.;
const TREE_MAX_WIDTH: f32 = 480.;
const TREE_HEIGHT: f32 = 220.;
const TREE_MIN_HEIGHT: f32 = 80.;
const TREE_MAX_HEIGHT: f32 = 900.;

/// The least a pane is dragged to, along a split.
const PANE_MIN: f32 = 80.;

/// What the tree's size is kept by, beside the files and over them.
const TREE_BESIDE: &str = "tree-beside";
const TREE_OVER: &str = "tree-over";

#[derive(Default)]
pub(super) struct Files {
    root: PathBuf,
    generation: u64,
    folders: HashMap<PathBuf, Read<Vec<Entry>>>,
    expanded: HashSet<PathBuf>,
    /// What Git says, by the folder it was asked in: the project's, and
    /// each repository nested in it that was opened.
    statuses: HashMap<PathBuf, git::Statuses>,
    /// What Git ignores, by the folder it was asked in, as the statuses.
    ignored: HashMap<PathBuf, HashSet<PathBuf>>,
    scroll: ScrollHandle,
    /// How the files shown are laid out, and the file of each pane.
    layout: Layout,
    shown: HashMap<PaneId, Shown>,
    /// The sizes dragged to, in pixels at the interface's own size: the
    /// tree's, and each pane's and split's by its key.
    sizes: HashMap<String, f32>,
}

/// A file shown in a pane, and its text once read.
struct Shown {
    path: PathBuf,
    text: Read<Entity<CodeViewState>>,
}

/// The color a file or a folder is named in, by what Git says of it.
fn status_color(status: FileStatus, colors: &ThemeColors) -> Hsla {
    match status {
        FileStatus::Untracked | FileStatus::Added => colors.success,
        FileStatus::Modified | FileStatus::Renamed => colors.warning,
        FileStatus::Deleted | FileStatus::Conflicted => colors.danger,
    }
}

impl Workspace {
    /// Reads the files of a project shown for the first time; otherwise
    /// reads again what is open, and the file shown, as a run may have
    /// changed them, keeping the folders open.
    pub(super) fn refresh_files(&mut self, cx: &mut Context<Self>) {
        if self.files.root != Path::new(&self.dir) || self.files.folders.is_empty() {
            self.reload_files(cx);
            return;
        }

        let loaded: Vec<PathBuf> = self.files.folders.keys().cloned().collect();

        for folder in loaded {
            self.read_folder(folder, cx);
        }

        for pane in self.files.layout.panes() {
            self.read_pane(pane, cx);
        }
    }

    fn reload_files(&mut self, cx: &mut Context<Self>) {
        self.files = Files {
            root: PathBuf::from(&self.dir),
            generation: self.files.generation + 1,
            ..Files::default()
        };

        if !self.files.root.as_os_str().is_empty() {
            self.read_folder(self.files.root.clone(), cx);
        }

        cx.notify();
    }

    /// Reads a folder, showing what was read of it before until it is read
    /// again; and what Git says when it is the project's or holds a
    /// repository.
    fn read_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let generation = self.files.generation;
        let root = path == self.files.root;

        self.files
            .folders
            .entry(path.clone())
            .or_insert(Read::Reading);

        cx.spawn(async move |this, cx| {
            let (path, result, repository) = cx
                .background_spawn(async move {
                    let result = file_tree::children(&path);
                    let repository = root || file_tree::holds_repository(&path);

                    (path, result, repository)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if this.files.generation != generation {
                    return;
                }

                let folder = match result {
                    Ok(entries) => Read::Here(entries),
                    Err(error) => Read::Failed(format!("Could not read this folder: {error}")),
                };

                if repository {
                    this.read_statuses(path.clone(), cx);
                }

                this.files.folders.insert(path, folder);
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks Git what it says of the files under a folder. A folder in no
    /// repository has nothing to mark.
    fn read_statuses(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let generation = self.files.generation;

        cx.spawn(async move |this, cx| {
            let (path, read, ignored) = cx
                .background_spawn(async move {
                    let read = git::statuses(&path);
                    let ignored = git::ignored(&path);

                    (path, read, ignored)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if this.files.generation != generation {
                    return;
                }

                this.files.ignored.insert(path.clone(), ignored);

                match read {
                    Ok(statuses) => this.files.statuses.insert(path, statuses),
                    Err(_) => this.files.statuses.remove(&path),
                };

                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.files.expanded.remove(&path) {
            self.files.expanded.insert(path.clone());

            if !matches!(
                self.files.folders.get(&path),
                Some(Read::Here(_) | Read::Reading)
            ) {
                self.read_folder(path, cx);
            }
        }

        cx.notify();
    }

    /// A file of the tree was pressed: it shows in the pane used last, or
    /// opens in the person's editor, as they chose.
    fn press_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        match self.explorer.opens {
            Opens::Viewer => self.show_file(path, None, cx),
            Opens::Editor => self.edit_file(&path, cx),
        }
    }

    /// Shows a file beside the tree: in the pane used last, or, with a
    /// side, in a new pane to the right of that one or under it.
    fn show_file(&mut self, path: PathBuf, split: Option<Side>, cx: &mut Context<Self>) {
        let pane = match split {
            Some(side) => self.files.layout.split(side),
            None => self.files.layout.open(),
        };

        self.files.shown.insert(
            pane,
            Shown {
                path,
                text: Read::Reading,
            },
        );

        self.read_pane(pane, cx);
        cx.notify();
    }

    /// Opens a file or a folder in the person's editor, which is given its
    /// path as text, as only a path in UTF-8 is.
    fn edit_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(path) = path.to_str() {
            cx.emit(WorkspaceEvent::OpenInEditor {
                path: path.to_string(),
            });
        }
    }

    fn close_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.files.layout.close(pane);
        self.files.shown.remove(&pane);

        // A size is kept for a node where it is; those of what is gone, or
        // was moved to another split, go.
        let kept = self.files.layout.keys();

        self.files
            .sizes
            .retain(|key, _| key == TREE_BESIDE || key == TREE_OVER || kept.contains(key));
        cx.notify();
    }

    fn focus_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if self.files.layout.focused() != Some(pane) {
            self.files.layout.focus(pane);
            cx.notify();
        }
    }

    /// Reads the file of a pane, off the UI thread. What was shown of it
    /// stays, scrolled where it was, until it is read again.
    fn read_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some(shown) = self.files.shown.get(&pane) else {
            return;
        };

        let path = shown.path.clone();
        let generation = self.files.generation;

        cx.spawn(async move |this, cx| {
            let (path, read) = cx
                .background_spawn(async move {
                    let read = file_tree::text(&path);

                    (path, read)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if this.files.generation != generation {
                    return;
                }

                // The pane may show another file by now, or be closed.
                let Some(shown) = this
                    .files
                    .shown
                    .get_mut(&pane)
                    .filter(|shown| shown.path == path)
                else {
                    return;
                };

                // The language is named by the file's extension, or by its
                // name when it has none, as a Dockerfile's is.
                let lang = path
                    .extension()
                    .or_else(|| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();

                shown.text = match (read, &shown.text) {
                    (Ok(text), Read::Here(state)) => {
                        state.update(cx, |state, cx| state.set_text(&text, &lang, cx));

                        Read::Here(state.clone())
                    }

                    (Ok(text), _) => Read::Here(cx.new(|cx| {
                        let mut state = CodeViewState::new(cx);

                        state.set_text(&text, &lang, cx);
                        state
                    })),

                    (Err(problem), _) => Read::Failed(problem),
                };

                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_files(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().colors.muted_foreground;
        let root = &self.files.root;
        let tree = v_flex()
            .id("project-files")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.files.scroll)
            .p_2()
            .child(
                div()
                    .px_2()
                    .pb_1()
                    .text_xs()
                    .text_color(muted)
                    .truncate()
                    .child(self.dir.clone()),
            )
            .child(self.render_folder(root, 0, cx));

        let tree = div()
            .relative()
            .size_full()
            .child(tree)
            .child(Scrollbar::vertical(
                "files-scrollbar",
                self.files.scroll.clone(),
            ))
            .into_any_element();

        let Some(shown) = self.files.layout.root() else {
            return tree;
        };

        let rem = window.rem_size();
        let files = self.render_node(shown, window, cx);

        // The files go to the right of the tree or under it, as the person
        // chose, and the tree keeps a size of its own each way. They keep
        // no least size, so a narrow panel cuts off none of the tree.
        let (split, key, size, least, most) = match self.explorer.beside {
            Beside::Right => (
                Resizable::horizontal("files-split"),
                TREE_BESIDE,
                TREE_WIDTH,
                TREE_MIN_WIDTH,
                TREE_MAX_WIDTH,
            ),
            Beside::Below => (
                Resizable::vertical("files-split-down"),
                TREE_OVER,
                TREE_HEIGHT,
                TREE_MIN_HEIGHT,
                TREE_MAX_HEIGHT,
            ),
        };
        let size = self.files.sizes.get(key).copied().unwrap_or(size);

        split
            .child(
                ResizablePanel::new(key)
                    .size(rems_from_px(size).to_pixels(rem))
                    .min(rems_from_px(least).to_pixels(rem))
                    .max(rems_from_px(most).to_pixels(rem))
                    .child(tree),
            )
            .child(ResizablePanel::new("files").min(Pixels::ZERO).child(files))
            .on_resize(cx.listener(move |this, size: &PanelSize, window, cx| {
                if size.key == key {
                    this.keep_size(size, least, most, window, cx);
                }
            }))
            .into_any_element()
    }

    /// Keeps the size a divider gave, at the interface's own size, as it
    /// grows with it.
    fn keep_size(
        &mut self,
        size: &PanelSize,
        least: f32,
        most: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pixel = rems_from_px(1.).to_pixels(window.rem_size());

        self.files
            .sizes
            .insert(size.key.to_string(), (size.size / pixel).clamp(least, most));
        cx.notify();
    }

    /// A pane with its file, or the panes of a split with a divider
    /// between each two, each as large as it was dragged to; those not
    /// dragged share what is left.
    fn render_node(&self, node: &Node, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (id, side, children) = match node {
            Node::Pane(pane) => return self.render_pane(*pane, cx),
            Node::Split { id, side, children } => (*id, *side, children),
        };

        let rem = window.rem_size();
        let split = match side {
            Side::Right => Resizable::horizontal(("panes-right", id as usize)),
            Side::Down => Resizable::vertical(("panes-down", id as usize)),
        };

        let panels: Vec<ResizablePanel> = children
            .iter()
            .map(|child| {
                let key = child.key_in(id);
                let size = self.files.sizes.get(&key).copied();

                let panel = ResizablePanel::new(key)
                    .min(rems_from_px(PANE_MIN).to_pixels(rem))
                    .child(self.render_node(child, window, cx));

                match size {
                    Some(size) => panel.size(rems_from_px(size).to_pixels(rem)),
                    None => panel,
                }
            })
            .collect();

        split
            .children(panels)
            .on_resize(cx.listener(|this, size: &PanelSize, window, cx| {
                this.keep_size(size, PANE_MIN, f32::MAX, window, cx);
            }))
            .into_any_element()
    }

    /// A pane: its file's path under the project, with ways to open it in
    /// the editor and to close the pane, over the file's text. The pane
    /// used last, which the next file opens in, says so when there are
    /// several.
    fn render_pane(&self, pane: PaneId, cx: &mut Context<Self>) -> AnyElement {
        let Some(shown) = self.files.shown.get(&pane) else {
            return div().into_any_element();
        };

        let colors = cx.theme().colors;
        let muted = colors.muted_foreground;
        let several = self.files.shown.len() > 1;
        let used = several && self.files.layout.focused() == Some(pane);
        let name = shown
            .path
            .strip_prefix(&self.files.root)
            .unwrap_or(&shown.path)
            .display()
            .to_string();
        let path = shown.path.clone();
        let index = pane.0 as usize;

        let header = h_flex()
            .flex_shrink_0()
            .h(rems_from_px(36.))
            .pl_3()
            .pr_1()
            .gap_2()
            .text_sm()
            .border_b_1()
            .border_color(colors.border)
            .when(used, |header| header.bg(colors.secondary))
            .child(Icon::new(IconName::FileText).small().color(match used {
                true => colors.primary,
                false => muted,
            }))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(
                Button::new(("pane-editor", index))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ExternalLink)
                    .tooltip("Open this file in the editor")
                    .on_click(cx.listener(move |this, _, _, cx| this.edit_file(&path, cx))),
            )
            .child(
                Button::new(("pane-close", index))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip("Close this file")
                    .on_click(cx.listener(move |this, _, _, cx| this.close_pane(pane, cx))),
            );

        let body = match &shown.text {
            Read::Reading => centered().child(Spinner::new()).into_any_element(),
            Read::Failed(problem) => message(problem.clone(), cx),
            Read::Here(state) if state.read(cx).is_empty() => message("This file is empty.", cx),
            Read::Here(state) => CodeView::new(("shown-file", index), state)
                .numbered(self.explorer.line_numbers)
                .colored(self.explorer.syntax)
                .into_any_element(),
        };

        // A press anywhere in it makes it the pane used last.
        v_flex()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.focus_pane(pane, cx)),
            )
            .child(header)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    /// What can be done with a file or a folder of the tree, in the menu
    /// the pointer's other button opens on it.
    fn entry_menu(workspace: &WeakEntity<Self>, path: &Path, file: bool) -> Vec<MenuItem> {
        let item = |label: &'static str,
                    icon: IconName,
                    act: fn(&mut Workspace, PathBuf, &mut Context<Workspace>)| {
            let workspace = workspace.clone();
            let path = path.to_path_buf();

            MenuItem::new(label).icon(icon).on_click(move |_, cx| {
                let _ = workspace.update(cx, |this, cx| act(this, path.clone(), cx));
            })
        };

        let mut items = Vec::new();

        if file {
            items.extend([
                item("Open", IconName::FileText, |this, path, cx| {
                    this.show_file(path, None, cx)
                }),
                item("Split Right", IconName::PanelRight, |this, path, cx| {
                    this.show_file(path, Some(Side::Right), cx)
                }),
                item("Split Down", IconName::ArrowDown, |this, path, cx| {
                    this.show_file(path, Some(Side::Down), cx)
                }),
                MenuItem::separator(),
                item(
                    "Give with the Next Task",
                    IconName::Plus,
                    |this, path, cx| this.take_files(vec![path], cx),
                ),
            ]);
        }

        items.extend([
            item(
                "Open in Editor",
                IconName::ExternalLink,
                |this, path, cx| this.edit_file(&path, cx),
            ),
            MenuItem::separator(),
            item("Copy Path", IconName::Copy, |_, path, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()))
            }),
            item(
                "Copy Path in the Project",
                IconName::Copy,
                |this, path, cx| {
                    let inside = path.strip_prefix(&this.files.root).unwrap_or(&path);

                    cx.write_to_clipboard(ClipboardItem::new_string(inside.display().to_string()))
                },
            ),
        ]);

        items
    }

    fn render_folder(&self, path: &Path, depth: usize, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().colors.muted_foreground;
        let message =
            move |text: String| div().px_2().py_1().text_xs().text_color(muted).child(text);
        let mut column = v_flex();

        match self.files.folders.get(path) {
            None => column.child(message("No project folder is open.".into())),
            Some(Read::Reading) => column.child(div().p_2().child(Spinner::new().xsmall())),
            Some(Read::Failed(problem)) => column.child(message(problem.clone())),
            Some(Read::Here(entries)) if entries.is_empty() => {
                column.child(message("This folder is empty.".into()))
            }
            Some(Read::Here(entries)) => {
                let colors = cx.theme().colors;
                let explorer = &self.explorer;
                let workspace = cx.weak_entity();
                let listed = file_tree::listed(entries, explorer.hidden, explorer.folders_first);
                let mut any = false;

                for (index, entry) in listed.into_iter().enumerate() {
                    let child = path.join(&entry.name);

                    // What Git ignores is left out, or named in gray.
                    let ignored = self
                        .files
                        .ignored
                        .values()
                        .any(|ignored| ignored.contains(&child));

                    if ignored && !explorer.ignored {
                        continue;
                    }

                    any = true;

                    let expanded = self.files.expanded.contains(&child);
                    let name = entry.name.to_string_lossy().into_owned();
                    let folder = entry.kind == Kind::Folder;
                    let file = entry.kind == Kind::File;
                    let shown = self.files.shown.values().any(|shown| shown.path == child);
                    let status = match explorer.git_marks {
                        true => git::status_at(&self.files.statuses, &child, folder),
                        false => None,
                    };
                    let color = status
                        .map(|status| status_color(status, &colors))
                        .or(ignored.then_some(colors.muted_foreground));
                    let said = status
                        .map(|status| format!(" · {}", status.words()))
                        .unwrap_or_default();
                    let icon = match (entry.kind, expanded) {
                        (Kind::Folder, true) => IconName::FolderOpen,
                        (Kind::Folder, false) => IconName::FolderClosed,
                        _ => IconName::FileText,
                    };
                    let id = ElementId::Name(format!("{}:{index}", path.display()).into());
                    let row = Button::new(id)
                        .ghost()
                        .small()
                        .flex_1()
                        .min_w_0()
                        .justify_start()
                        .pl(rems_from_px(
                            8. + explorer.indent.pixels() * depth.min(16) as f32,
                        ))
                        .truncate()
                        .icon(icon)
                        .label(name.clone())
                        .selected(shown)
                        .when_some(color, |row, color| row.text_color(color));
                    let row = if folder {
                        let folder = child.clone();

                        row.tooltip(format!("{name}{said}")).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.toggle_folder(folder.clone(), cx);
                            },
                        ))
                    } else if file {
                        let file = child.clone();

                        row.tooltip(format!("{name}{said}")).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.press_file(file.clone(), cx);
                            },
                        ))
                    } else {
                        row.disabled(true)
                    };

                    // A letter says what Git says of a file; a dot, that a
                    // folder holds what it says of some.
                    let mark = h_flex()
                        .flex_none()
                        .w(rems_from_px(20.))
                        .justify_center()
                        .when_some(status.zip(color), |mark, (status, color)| match folder {
                            true => {
                                mark.child(div().size(rems_from_px(6.)).rounded_full().bg(color))
                            }
                            false => mark
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(color)
                                .child(status.letter()),
                        });

                    let line = h_flex().w_full().items_center().child(row).child(mark);

                    // The pointer's other button opens what can be done
                    // with it.
                    let line = match folder || file {
                        true => {
                            let workspace = workspace.clone();
                            let path = child.clone();
                            let id = ElementId::Name(format!("menu:{}", child.display()).into());

                            ContextMenu::new(id, line)
                                .items(move |_, _| Self::entry_menu(&workspace, &path, file))
                                .into_any_element()
                        }
                        false => line.into_any_element(),
                    };

                    column = column.child(line).when(expanded, |column| {
                        column.child(self.render_folder(&child, depth + 1, cx))
                    });
                }

                if !any {
                    return column.child(message("Nothing here is listed.".into()));
                }

                column
            }
        }
    }
}
