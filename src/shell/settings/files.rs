//! The explorer of the project's files and the files it shows
//! (`preferences::Explorer`): what the tree lists and how, what a press on
//! a file does, where the files show, and how one reads. Each choice is in
//! force at once, in every project open.

use gpui::{Context, ParentElement as _, Styled as _, WeakEntity};
use ui::{
    Button, IconName, SettingsGroup, SettingsItem, SettingsPage, Sizable as _, Switch, h_flex,
};

use super::window::segments;
use super::{SettingsView, described, note};
use crate::preferences::{Beside, Explorer, Indent, Opens};

/// A setting that is on or off.
fn switch(
    name: &'static str,
    title: &'static str,
    about: &'static str,
    on: bool,
    view: &WeakEntity<SettingsView>,
    set: fn(&mut Explorer, bool),
) -> SettingsItem {
    let view = view.clone();

    SettingsItem::new(move |_, cx| {
        let view = view.clone();

        h_flex()
            .gap_4()
            .justify_between()
            .child(described(title, about, cx))
            .child(
                Switch::new(name)
                    .checked(on)
                    .on_change(move |checked, _, cx| {
                        let on = *checked;

                        SettingsView::prefer(
                            &view,
                            |preferences| set(&mut preferences.explorer, on),
                            cx,
                        )
                    }),
            )
    })
    .keywords([title, about, "files", "explorer", "tree"])
}

impl SettingsView {
    pub(super) fn files_page(&self, cx: &mut Context<Self>) -> SettingsPage {
        let view = cx.weak_entity();
        let explorer = &self.preferences.explorer;

        let hidden = switch(
            "files-hidden",
            "Hidden files",
            "The files and folders whose name starts with a dot, such as .env and .github.",
            explorer.hidden,
            &view,
            |explorer, on| explorer.hidden = on,
        );

        let ignored = switch(
            "files-ignored",
            "What Git ignores",
            "What the project's .gitignore leaves out, such as what a build writes. Listed, it is named in gray.",
            explorer.ignored,
            &view,
            |explorer, on| explorer.ignored = on,
        );

        let folders_first = switch(
            "files-folders-first",
            "Folders first",
            "A folder's folders before its files. Off lists them all by name.",
            explorer.folders_first,
            &view,
            |explorer, on| explorer.folders_first = on,
        );

        let git_marks = switch(
            "files-git-marks",
            "Git marks",
            "The color and the letter that say what Git says of a file: modified, added, untracked, deleted.",
            explorer.git_marks,
            &view,
            |explorer, on| explorer.git_marks = on,
        );

        let indent = explorer.indent;
        let indenting = view.clone();
        let indent_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Indentation",
                    "How far what a folder holds is set in from it.",
                    cx,
                ))
                .child(segments(
                    "files-indent",
                    &Indent::ALL,
                    indent,
                    Indent::label,
                    &indenting,
                    |preferences, chosen| preferences.explorer.indent = chosen,
                ))
        })
        .keywords(["indentation", "indent", "tree", "files", "explorer"]);

        let opens = explorer.opens;
        let opening = view.clone();
        let opens_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "A press on a file",
                    "Shows it beside the tree, or opens it in your editor. The file's menu, on the pointer's other button, has both.",
                    cx,
                ))
                .child(segments(
                    "files-opens",
                    &Opens::ALL,
                    opens,
                    Opens::label,
                    &opening,
                    |preferences, chosen| preferences.explorer.opens = chosen,
                ))
        })
        .keywords(["press", "click", "open", "editor", "files", "explorer"]);

        let beside = explorer.beside;
        let placing = view.clone();
        let beside_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Where files show",
                    "To the right of the tree, or under it, which leaves each file the panel's whole width.",
                    cx,
                ))
                .child(segments(
                    "files-beside",
                    &Beside::ALL,
                    beside,
                    Beside::label,
                    &placing,
                    |preferences, chosen| preferences.explorer.beside = chosen,
                ))
        })
        .keywords(["where", "right", "below", "viewer", "files", "layout"]);

        let line_numbers = switch(
            "files-line-numbers",
            "Line numbers",
            "The number of each line, before it.",
            explorer.line_numbers,
            &view,
            |explorer, on| explorer.line_numbers = on,
        );

        let syntax = switch(
            "files-syntax",
            "Syntax colors",
            "The words of a file in the colors of its language. Off shows plain text.",
            explorer.syntax,
            &view,
            |explorer, on| explorer.syntax = on,
        );

        let splitting = SettingsItem::new(|_, cx| {
            note(
                "To read several files at once, press a file with the pointer's other button: Split Right shows it beside the file you used last, and Split Down under it. A file pressed shows in the one used last, and the dividers between them drag.",
                cx,
            )
        })
        .keywords(["split", "right", "down", "several", "panes", "files"]);

        let changed = *explorer != Explorer::default();
        let restoring = view.clone();
        let restore = SettingsItem::new(move |_, cx| {
            let view = restoring.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(note(
                    "These are the same in every project, and are kept with the window's preferences.",
                    cx,
                ))
                .child(
                    Button::new("files-restore")
                        .outline()
                        .small()
                        .icon(IconName::RotateCcw)
                        .label("Restore Defaults")
                        .disabled(!changed)
                        .tooltip("Everything on this page as it was at first")
                        .on_click(move |_, _, cx| {
                            SettingsView::prefer(
                                &view,
                                |preferences| preferences.explorer = Explorer::default(),
                                cx,
                            )
                        }),
                )
        })
        .keywords(["restore", "defaults", "reset", "files"]);

        SettingsPage::new("Files")
            .group(
                SettingsGroup::new()
                    .title("Explorer")
                    .description("What the tree of the project's files lists, and how. It opens with its button in the toolbar, or Ctrl-Alt-E.")
                    .item(hidden)
                    .item(ignored)
                    .item(folders_first)
                    .item(git_marks)
                    .item(indent_item)
                    .item(opens_item),
            )
            .group(
                SettingsGroup::new()
                    .title("Files Shown")
                    .description("Where a file shows and how it reads.")
                    .item(beside_item)
                    .item(line_numbers)
                    .item(syntax)
                    .item(splitting),
            )
            .group(SettingsGroup::new().item(restore))
    }
}
