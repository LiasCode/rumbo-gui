//! A file named in the composer with `@` (`crate::mention`): while one is
//! being typed, the files of the project it could be show over the
//! composer, and Up, Down, and Enter choose one. The file chosen is given
//! with what is sent next, and its path takes the place of what was typed.
//! The files are those Git knows or would take, or, outside Git, those
//! found under the folder; they are listed again each time a mention
//! starts, on a background thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, prelude::FluentBuilder as _,
};
use ui::{ActiveTheme as _, CAPTION, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::Workspace;
use crate::git;
use crate::mention::{self, Mention};

/// How many files show to choose from.
const SHOWN: usize = 8;

#[derive(Default)]
pub(super) struct Mentions {
    /// The project's files, by their paths from its folder, as listed
    /// last; none until they are.
    files: Option<Arc<Vec<String>>>,
    listing: Option<Task<()>>,
    /// The mention being typed, with the files it could be.
    open: Option<Open>,
}

struct Open {
    mention: Mention,
    found: Vec<String>,
    chosen: usize,
}

impl Workspace {
    /// The composer's text changed: shows the files a mention at the
    /// cursor could be, or puts them away when there is none.
    pub(super) fn mention_typed(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.composer.read(cx);

            (composer.value().to_string(), composer.cursor())
        };

        let Some(mention) = mention::at(&text, cursor) else {
            self.close_mention(cx);

            return;
        };

        // The files may have changed since the mention before.
        if self.mentions.open.is_none() {
            self.list_files(cx);
        }

        self.mentions.open = Some(Open {
            found: self.found(&mention.query),
            mention,
            chosen: 0,
        });
        cx.notify();
    }

    fn found(&self, query: &str) -> Vec<String> {
        match &self.mentions.files {
            Some(files) => mention::matches(files, query, SHOWN)
                .into_iter()
                .map(str::to_string)
                .collect(),
            None => Vec::new(),
        }
    }

    /// Lists the project's files again, and shows those the mention being
    /// typed could be once they are here.
    fn list_files(&mut self, cx: &mut Context<Self>) {
        let dir = PathBuf::from(&self.dir);

        self.mentions.listing = Some(cx.spawn(async move |this, cx| {
            let files = cx
                .background_spawn(async move {
                    git::files(&dir).unwrap_or_else(|_| mention::walk(&dir))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.mentions.files = Some(Arc::new(files));
                this.mentions.listing = None;

                let query = this
                    .mentions
                    .open
                    .as_ref()
                    .map(|open| open.mention.query.clone());

                if let Some(query) = query {
                    let found = this.found(&query);

                    if let Some(open) = &mut this.mentions.open {
                        open.chosen = open.chosen.min(found.len().saturating_sub(1));
                        open.found = found;
                    }
                }

                cx.notify();
            });
        }));
    }

    /// Puts the files of a mention away, and says whether any showed.
    pub(super) fn close_mention(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.mentions.open.take().is_some();

        if open {
            cx.notify();
        }

        open
    }

    /// Moves along the files of the mention, and says whether any show.
    pub(super) fn move_mention(&mut self, step: isize, cx: &mut Context<Self>) -> bool {
        let Some(open) = &mut self.mentions.open else {
            return false;
        };

        if !open.found.is_empty() {
            let count = open.found.len() as isize;

            open.chosen = (open.chosen as isize + step).rem_euclid(count) as usize;
        }

        cx.notify();

        true
    }

    /// Chooses a file of the mention, the one marked unless `index` says
    /// another: its path takes the place of what was typed, and the file
    /// goes with what is sent next. False when no file shows to choose.
    pub(super) fn choose_mention(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(open) = &self.mentions.open else {
            return false;
        };

        let Some(path) = open.found.get(index.unwrap_or(open.chosen)).cloned() else {
            return false;
        };

        let text = self.composer.read(cx).value().to_string();
        let (replaced, cursor) = mention::replace(&text, &open.mention, &path);

        self.composer.update(cx, |composer, cx| {
            composer.set_value(replaced, window, cx);
            composer.set_cursor(cursor, window, cx);
        });

        // A file Git still lists and the folder no longer has is named,
        // and not given.
        let file = Path::new(&self.dir).join(&path);

        if file.is_file() {
            self.take_files(vec![file], cx);
        }

        self.mentions.open = None;
        self.focus(window, cx);
        cx.notify();

        true
    }

    /// The files the mention being typed could be, over the composer.
    pub(super) fn render_mentions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.mentions.open.as_ref()?;
        let colors = cx.theme().colors;
        let muted = colors.muted_foreground;

        let says = |text: &str| {
            div()
                .px_2()
                .py_1()
                .text_size(CAPTION)
                .text_color(muted)
                .child(text.to_string())
        };

        let list = v_flex()
            .w_full()
            .p_1()
            .gap_px()
            .rounded_lg()
            .border_1()
            .border_color(colors.border)
            .bg(colors.popover)
            .shadow(cx.theme().floating_shadow_small());

        if open.found.is_empty() {
            let why = match (&self.mentions.files, &self.mentions.listing) {
                (None, _) => "Listing the project's files",
                (Some(_), Some(_)) if open.mention.query.is_empty() => {
                    "Listing the project's files"
                }
                (Some(files), _) if files.is_empty() => "The project has no files to give",
                _ => "No file of the project matches. Escape puts this away",
            };

            return Some(list.child(says(why)).into_any_element());
        }

        let files = open.found.iter().enumerate().map(|(index, path)| {
            let (folder, name) = match path.rsplit_once('/') {
                Some((folder, name)) => (folder.to_string(), name.to_string()),
                None => (String::new(), path.clone()),
            };
            let chosen = index == open.chosen;

            h_flex()
                .id(("mention", index))
                .px_2()
                .py_1()
                .gap_2()
                .items_center()
                .rounded_md()
                .text_sm()
                .cursor_pointer()
                .map(|row| match chosen {
                    true => row.bg(colors.primary).text_color(colors.primary_foreground),
                    false => row.hover(|row| row.bg(colors.secondary)),
                })
                .child(Icon::new(IconName::FileText).xsmall().color(match chosen {
                    true => colors.primary_foreground,
                    false => muted,
                }))
                .child(div().flex_shrink_0().child(name))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(CAPTION)
                        .text_color(match chosen {
                            true => colors.primary_foreground,
                            false => muted,
                        })
                        .child(folder),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_mention(Some(index), window, cx);
                }))
        });

        Some(
            list.children(files)
                .child(says(
                    "Enter gives the file with the task and names it · Escape puts this away",
                ))
                .into_any_element(),
        )
    }
}
