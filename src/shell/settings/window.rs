//! The window's own preferences, which it keeps itself: how it looks, how
//! big it is drawn, what it says when a run ends, and the editor a project
//! opens in. Each has every choice in view, and a change is in force at
//! once.

use std::ffi::OsString;

use gpui::{
    AppContext as _, Context, ElementId, Entity, ParentElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, prelude::FluentBuilder as _,
};
use ui::{
    ActiveTheme as _, Button, IconName, Input, InputEvent, InputState, Select, SelectEvent,
    SelectItem, SelectState, SettingsGroup, SettingsItem, SettingsPage, Sizable as _, Switch,
    Toggle, ToggleGroup, h_flex, rems_from_px, v_flex,
};

use super::rows::CONTROL_WIDTH;
use super::{SettingsView, chosen, described, note};
use crate::editor;
use crate::environment::Environment;
use crate::preferences::{self, Face, Preferences, Theme, Width};

/// What the editor's list holds for the editor found on the PATH, and for
/// typing a command. No command starts so.
const AUTOMATIC: &str = "\u{0}automatic";
const TYPE: &str = "\u{0}type";

/// The controls of the preferences that are chosen from a list.
pub(super) struct Controls {
    zoom: Entity<SelectState>,
    editor: Entity<SelectState>,
    /// Where a command of the person's own is typed, and whether it shows
    /// in place of the list.
    command: Entity<InputState>,
    typing: bool,
    /// The known editors on the PATH the hosts get.
    found: Vec<String>,
}

impl Controls {
    pub(super) fn new(
        preferences: &Preferences,
        environment: &Environment,
        window: &mut Window,
        cx: &mut Context<SettingsView>,
    ) -> (Self, Vec<Subscription>) {
        let found = search_path(environment)
            .map(|path| editor::found(&path))
            .unwrap_or_default();

        let zoom = cx.new(|cx| {
            let position = preferences::ZOOMS
                .iter()
                .position(|zoom| *zoom == preferences.zoom());

            SelectState::new(zoom_items(), position, window, cx)
        });
        let editor = cx.new(|cx| {
            let items = editor_items(&found, &preferences.editor);
            let position = editor_position(&found, &preferences.editor);

            SelectState::new(items, Some(position), window, cx)
        });
        let command = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("zed, code --new-window, …")
                .default_value(preferences.editor.clone())
        });

        let subscriptions = vec![
            cx.subscribe(&zoom, |view, _, event: &SelectEvent, cx| {
                let SelectEvent::Change(value) = event;

                if let Ok(zoom) = value.parse::<u32>() {
                    view.preferred(|preferences| preferences.set_zoom(zoom), cx);
                }
            }),
            cx.subscribe_in(
                &editor,
                window,
                |view, _, event: &SelectEvent, window, cx| {
                    let SelectEvent::Change(value) = event;

                    view.chose_editor(value, window, cx);
                },
            ),
            cx.subscribe(&command, |view, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Submit | InputEvent::Blur) {
                    view.typed_editor(cx);
                }
            }),
        ];

        let controls = Controls {
            zoom,
            editor,
            command,
            typing: false,
            found,
        };

        (controls, subscriptions)
    }

    /// Shows what the preferences hold now, which the window may have
    /// changed, as Ctrl-+ does the size.
    pub(super) fn show(&self, preferences: &Preferences, cx: &mut Context<SettingsView>) {
        let zoom = preferences.zoom().to_string();

        self.zoom
            .update(cx, |list, cx| list.set_selected_value(&zoom, cx));

        let items = editor_items(&self.found, &preferences.editor);
        let value = match preferences.editor.trim() {
            "" => AUTOMATIC.to_string(),
            command => command.to_string(),
        };

        self.editor.update(cx, |list, cx| {
            list.set_items(items, cx);
            list.set_selected_value(&value, cx);
        });
    }
}

/// The PATH the hosts get, where an editor is looked for.
fn search_path(environment: &Environment) -> Option<OsString> {
    environment
        .variables()
        .iter()
        .find(|(name, _)| name == "PATH")
        .map(|(_, value)| value.clone())
        .or_else(|| std::env::var_os("PATH"))
}

fn zoom_items() -> Vec<SelectItem> {
    preferences::ZOOMS
        .iter()
        .map(|zoom| {
            let item = SelectItem::new(zoom.to_string()).label(format!("{zoom}%"));

            match *zoom == preferences::OWN_ZOOM {
                true => item.description("The window's own size"),
                false => item,
            }
        })
        .collect()
}

/// What the editor's list holds: the editor found, each known editor
/// there is, the command chosen when it is another, and a way to type one.
fn editor_items(found: &[String], chosen: &str) -> Vec<SelectItem> {
    let automatic = match found.first() {
        Some(first) => format!("{first}, the first editor found on the PATH"),
        None => "No known editor is on the PATH, so choose a command".to_string(),
    };

    let mut items = vec![
        SelectItem::new(AUTOMATIC)
            .label("Automatic")
            .description(automatic),
    ];

    items.extend(
        editor::choices(found, chosen)
            .into_iter()
            .map(|command| SelectItem::new(command.clone()).label(command)),
    );

    items.push(
        SelectItem::new(TYPE)
            .label("Type a command…")
            .description("Another editor, or one with its arguments"),
    );

    items
}

/// Which of the editor's list shows: the command chosen, or the editor
/// found while none is.
fn editor_position(found: &[String], chosen: &str) -> usize {
    editor::choices(found, chosen)
        .iter()
        .position(|command| command == chosen.trim())
        .map(|position| position + 1)
        .unwrap_or(0)
}

/// One choice of a few, all in view.
pub(super) fn segments<T: Copy + PartialEq + 'static>(
    name: &'static str,
    choices: &'static [T],
    current: T,
    label: fn(T) -> &'static str,
    view: &WeakEntity<SettingsView>,
    choose: fn(&mut Preferences, T),
) -> ToggleGroup {
    let view = view.clone();

    ToggleGroup::new()
        .outline()
        .small()
        .single()
        .children(choices.iter().map(|choice| {
            Toggle::new(ElementId::Name(format!("{name}-{}", label(*choice)).into()))
                .label(label(*choice))
                .checked(*choice == current)
        }))
        .on_change(move |checks: &[bool], _, cx| {
            if let Some(chosen) = chosen(choices, checks) {
                SettingsView::prefer(&view, |preferences| choose(preferences, chosen), cx)
            }
        })
}

impl SettingsView {
    /// The person chose in the editor's list: the editor found, a command,
    /// or to type one.
    fn chose_editor(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        if value == TYPE {
            let held = self.preferences.editor.clone();

            self.window.typing = true;
            self.window.command.update(cx, |field, cx| {
                field.set_value(held, window, cx);
                field.focus(window, cx);
            });
            cx.notify();

            return;
        }

        let command = match value == AUTOMATIC {
            true => String::new(),
            false => value.to_string(),
        };

        self.preferred(|preferences| preferences.editor = command, cx);
    }

    /// The person is done typing the editor's command: it is kept, and the
    /// list shows again with it.
    fn typed_editor(&mut self, cx: &mut Context<Self>) {
        if !self.window.typing {
            return;
        }

        let command = self.window.command.read(cx).value().trim().to_string();

        self.window.typing = false;
        self.preferred(|preferences| preferences.editor = command, cx);
        self.window.show(&self.preferences.clone(), cx);
    }

    pub(super) fn window_page(&self, cx: &mut Context<Self>) -> SettingsPage {
        let view = cx.weak_entity();
        let preferences = &self.preferences;

        let theme = preferences.theme;
        let theming = view.clone();
        let theme_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Theme",
                    "System follows the desktop, and changes when it does.",
                    cx,
                ))
                .child(segments(
                    "theme",
                    &Theme::ALL,
                    theme,
                    Theme::label,
                    &theming,
                    |preferences, chosen| preferences.theme = chosen,
                ))
        })
        .keywords(["theme", "dark", "light", "appearance", "color"]);

        let typeface = preferences.typeface;
        let facing = view.clone();
        let typeface_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Typeface",
                    "What everything is drawn in. System is the desktop's interface font.",
                    cx,
                ))
                .child(segments(
                    "typeface",
                    &Face::ALL,
                    typeface,
                    Face::label,
                    &facing,
                    |preferences, chosen| preferences.typeface = chosen,
                ))
        })
        .keywords([
            "typeface",
            "font",
            "inter",
            "montserrat",
            "shantell",
            "system",
        ]);

        let zoom = self.window.zoom.clone();
        let zoom_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Size",
                    "How big everything is drawn. Ctrl-+ and Ctrl-- step through the sizes from anywhere, and Ctrl-0 goes back to the window's own.",
                    cx,
                ))
                .child(
                    div()
                        .w(rems_from_px(CONTROL_WIDTH))
                        .flex_shrink_0()
                        .child(Select::new(&zoom).small()),
                )
        })
        .keywords(["size", "zoom", "bigger", "smaller", "scale", "percent"]);

        let width = preferences.width;
        let widening = view.clone();
        let width_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Conversation width",
                    "How wide the conversation and the composer grow in a large window.",
                    cx,
                ))
                .child(segments(
                    "width",
                    &Width::ALL,
                    width,
                    Width::label,
                    &widening,
                    |preferences, chosen| preferences.width = chosen,
                ))
        })
        .keywords(["width", "wide", "narrow", "chat", "conversation"]);

        let quiet = preferences.quiet;
        let quieting = view.clone();
        let notify_item = SettingsItem::new(move |_, cx| {
            let view = quieting.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Say when a run ends elsewhere",
                    "A notification when a run ends in a session that is not shown. The sidebar marks the session either way.",
                    cx,
                ))
                .child(
                    Switch::new("notify")
                        .checked(!quiet)
                        .on_change(move |checked, _, cx| {
                            let quiet = !*checked;

                            Self::prefer(&view, |preferences| preferences.quiet = quiet, cx)
                        }),
                )
        })
        .keywords(["notification", "notify", "background", "quiet"]);

        let desktop = preferences.desktop_notifications;
        let telling = view.clone();
        let desktop_item = SettingsItem::new(move |_, cx| {
            let view = telling.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Notify from the desktop",
                    "A notification of the desktop when a run ends while you work in another window. Pressing it shows the session.",
                    cx,
                ))
                .child(
                    Switch::new("desktop-notifications")
                        .checked(desktop)
                        .on_change(move |checked, _, cx| {
                            let desktop = *checked;

                            Self::prefer(
                                &view,
                                |preferences| preferences.desktop_notifications = desktop,
                                cx,
                            )
                        }),
                )
        })
        .keywords(["notification", "notify", "desktop", "system", "background"]);

        let editor = self.window.editor.clone();
        let command = self.window.command.clone();
        let typing = self.window.typing;
        let editor_item = SettingsItem::new(move |_, cx| {
            let control = match typing {
                true => div().child(Input::new(&command).small()),
                false => div().child(Select::new(&editor).small()),
            };

            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Editor",
                    "What opens a project's folder and its files, with Ctrl-Shift-E and from the files panel.",
                    cx,
                ))
                .child(
                    control
                        .w(rems_from_px(CONTROL_WIDTH))
                        .flex_shrink_0(),
                )
        })
        .keywords(["editor", "open", "zed", "code", "cursor", "command"]);

        let kept = match &self.path {
            Some(path) => format!("The window keeps its preferences in {}.", path.display()),
            None => "Without $HOME, they are kept for this start only.".into(),
        };
        let problem = self.problem.clone();
        let changed = preferences.restored() != *preferences;
        let restoring = view.clone();
        let kept_item = SettingsItem::new(move |_, cx| {
            let view = restoring.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(v_flex().min_w_0().gap_1().child(note(&kept, cx)).when_some(
                    problem.clone(),
                    |column, problem| {
                        column.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().colors.danger)
                                .child(problem),
                        )
                    },
                ))
                .child(
                    Button::new("restore-defaults")
                        .outline()
                        .small()
                        .icon(IconName::RotateCcw)
                        .label("Restore Defaults")
                        .disabled(!changed)
                        .tooltip(
                            "Everything on this page as it was at first. The projects pinned stay.",
                        )
                        .on_click(move |_, _, cx| {
                            Self::prefer(
                                &view,
                                |preferences| *preferences = preferences.restored(),
                                cx,
                            );

                            let _ = view.update(cx, |view, cx| {
                                view.window.show(&view.preferences.clone(), cx)
                            });
                        }),
                )
        })
        .keywords(["restore", "defaults", "reset", "preferences"]);

        SettingsPage::new("Window")
            .group(
                SettingsGroup::new()
                    .title("Appearance")
                    .item(theme_item)
                    .item(typeface_item)
                    .item(zoom_item)
                    .item(width_item),
            )
            .group(
                SettingsGroup::new()
                    .title("Behavior")
                    .item(notify_item)
                    .item(desktop_item)
                    .item(editor_item),
            )
            .group(SettingsGroup::new().item(kept_item))
    }
}
