//! rumbo's plugins, which bring it providers, front ends, extensions, and
//! skills at once. No host says them, so they are asked of rumbo's command
//! line (`crate::plugins`), on a background thread: the plugins there are,
//! what one brings, and adding, updating, and removing one. What rumbo
//! answers shows as it says it.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{
    AppContext as _, Context, Entity, ParentElement as _, PathPromptOptions, Styled as _,
    Subscription, Window, div,
};
use ui::{
    Button, IconName, Input, InputEvent, InputState, SettingsGroup, SettingsItem, SettingsPage,
    Sizable as _, Spinner, Toast, h_flex, rems_from_px,
};

use super::super::catalog;
use super::rows::CONTROL_WIDTH;
use super::{Asked, SettingsView, asked, described, element_id, named, note, said, unlisted};
use crate::plugins::{self, Plugin};

/// What the page of the plugins holds.
pub(super) struct Plugins {
    listed: Asked<Vec<Plugin>>,
    /// What rumbo says each plugin opened brings.
    details: HashMap<String, Asked<String>>,
    /// Where a plugin is added from, and the tools of rumbo's its
    /// extensions may take the place of.
    source: Entity<InputState>,
    replaces: Entity<InputState>,
    /// What rumbo is doing meanwhile, such as adding one; one thing at a
    /// time.
    busy: Option<String>,
    /// One was just added, so its fields are emptied when the page is next
    /// drawn, where a field can be changed.
    added: bool,
}

/// A change to the plugins there are.
enum Work {
    Add { source: String, replaces: String },
    Update(String),
    Remove(String),
}

impl Work {
    /// What is said while rumbo does it.
    fn doing(&self) -> String {
        match self {
            Work::Add { source, .. } => format!("Adding {source}"),
            Work::Update(name) => format!("Updating {name}"),
            Work::Remove(name) => format!("Removing {name}"),
        }
    }

    /// What is said once it is done, over what rumbo answered.
    fn done(&self) -> String {
        match self {
            Work::Add { .. } => "Plugin added".into(),
            Work::Update(name) => format!("{name} is up to date"),
            Work::Remove(name) => format!("{name} removed"),
        }
    }
}

impl Plugins {
    pub(super) fn new(
        window: &mut Window,
        cx: &mut Context<SettingsView>,
    ) -> (Self, Vec<Subscription>) {
        let source = cx.new(|cx| {
            InputState::new(window, cx).placeholder("/path/to/plugin or https://host/repository")
        });
        let replaces = cx.new(|cx| InputState::new(window, cx).placeholder("None"));

        let adds =
            |view: &mut SettingsView, _, event: &InputEvent, cx: &mut Context<SettingsView>| {
                match event {
                    InputEvent::Change => cx.notify(),
                    InputEvent::Submit => view.add_plugin(cx),
                    _ => {}
                }
            };
        let subscriptions = vec![cx.subscribe(&source, adds), cx.subscribe(&replaces, adds)];

        let plugins = Plugins {
            listed: Asked::Asking,
            details: HashMap::new(),
            source,
            replaces,
            busy: None,
            added: false,
        };

        (plugins, subscriptions)
    }
}

impl SettingsView {
    /// Empties the fields a plugin was just added with.
    pub(super) fn settle_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.plugins.added) {
            return;
        }

        for field in [&self.plugins.source, &self.plugins.replaces] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }

    /// Asks rumbo for its plugins again. What showed stays until it
    /// answers.
    pub(super) fn refresh_plugins(&mut self, cx: &mut Context<Self>) {
        let rumbo = self.rumbo.clone();
        let environment = self.environment.clone();

        cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(
                    async move { plugins::list(&rumbo, &catalog::home(), &environment) },
                )
                .await;

            let _ = this.update(cx, |this, cx| {
                if let Ok(listed) = &listed {
                    this.plugins
                        .details
                        .retain(|name, _| listed.iter().any(|plugin| plugin.name == *name));
                }

                this.plugins.listed = asked(listed);
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows what a plugin brings, asking rumbo, or puts it away again.
    fn toggle_plugin(&mut self, name: String, cx: &mut Context<Self>) {
        if self.plugins.details.remove(&name).is_some() {
            cx.notify();

            return;
        }

        self.plugins.details.insert(name.clone(), Asked::Asking);
        cx.notify();

        let rumbo = self.rumbo.clone();
        let environment = self.environment.clone();

        cx.spawn(async move |this, cx| {
            let shown = name.clone();
            let said = cx
                .background_spawn(async move {
                    plugins::show(&rumbo, &catalog::home(), &shown, &environment)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                // Unless it was put away meanwhile.
                if let Some(details) = this.plugins.details.get_mut(&name) {
                    *details = asked(said);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Adds the plugin the fields name.
    fn add_plugin(&mut self, cx: &mut Context<Self>) {
        let source = self.plugins.source.read(cx).value().trim().to_string();
        let replaces = self.plugins.replaces.read(cx).value().trim().to_string();

        if !source.is_empty() {
            self.work_on_plugins(Work::Add { source, replaces }, cx);
        }
    }

    /// Has rumbo change its plugins, and says how it went in a
    /// notification, with what rumbo answered. What the plugins bring is
    /// asked again after it, here and of the host.
    fn work_on_plugins(&mut self, work: Work, cx: &mut Context<Self>) {
        if self.plugins.busy.is_some() {
            return;
        }

        self.plugins.busy = Some(work.doing());
        cx.notify();

        let rumbo = self.rumbo.clone();
        let environment = self.environment.clone();
        let done = work.done();
        let added = matches!(work, Work::Add { .. });

        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_spawn(async move {
                    let home = catalog::home();

                    match &work {
                        Work::Add { source, replaces } => {
                            plugins::add(&rumbo, &home, source, replaces, &environment)
                        }
                        Work::Update(name) => plugins::update(&rumbo, &home, name, &environment),
                        Work::Remove(name) => plugins::remove(&rumbo, &home, name, &environment),
                    }
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                let toast = match &answer {
                    Ok(said) => Toast::new(done).description(said.clone()).success(),
                    Err(problem) => Toast::new(problem.clone()).danger(),
                };

                this.toasts.update(cx, |toasts, cx| {
                    toasts.push(toast, cx);
                });
                this.plugins.busy = None;
                this.plugins.details.clear();

                this.plugins.added = added && answer.is_ok();
                this.refresh_plugins(cx);
                this.refresh(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks before removing a plugin, which takes what it brought with it.
    fn remove_plugin(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.weak_entity();

        self.dialogs.update(cx, |dialogs, cx| {
            dialogs.open(
                move |dialog, _, _| {
                    let view = view.clone();
                    let name = name.clone();

                    dialog
                        .title(format!("Remove {name}"))
                        .child(format!(
                            "This removes the plugin {name} from rumbo, with the providers, front ends, extensions, and skills it brings, and what was set for them. A folder it was added from is not touched."
                        ))
                        .danger()
                        .on_ok("Remove", move |_, cx| {
                            let _ = view.update(cx, |view, cx| {
                                view.work_on_plugins(Work::Remove(name.clone()), cx)
                            });

                            true
                        })
                },
                window,
                cx,
            )
        });
    }

    /// Asks the desktop for the folder of a plugin, and puts it in the
    /// field.
    fn choose_plugin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };

            let Some(folder) = paths.into_iter().next() else {
                return;
            };

            let _ = this.update_in(cx, |this, window, cx| {
                this.plugins.source.update(cx, |field, cx| {
                    field.set_value(shown(folder), window, cx);
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn plugins_page(&self, cx: &mut Context<Self>) -> SettingsPage {
        let mut page = SettingsPage::new("Plugins");
        let view = cx.weak_entity();
        let busy = self.plugins.busy.clone();

        match &self.plugins.listed {
            Asked::Here(listed) => {
                for plugin in listed {
                    page = page.group(self.plugin_group(plugin, cx));
                }
            }

            waiting => {
                let waiting = unlisted(waiting);

                page = page.group(
                    SettingsGroup::new().item(SettingsItem::new(move |_, cx| said(&waiting, cx))),
                );
            }
        }

        let words = ["add", "plugin", "install", "git", "folder"];

        let source = self.plugins.source.clone();
        let choosing = view.clone();
        let source_item = SettingsItem::new(move |_, cx| {
            let view = choosing.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Source",
                    "A folder on this computer, which rumbo uses where it is, or the address of a Git repository, which it copies and can update.",
                    cx,
                ))
                .child(
                    h_flex()
                        .w(rems_from_px(CONTROL_WIDTH + 80.))
                        .flex_shrink_0()
                        .gap_1()
                        .child(div().flex_1().min_w_0().child(Input::new(&source).small()))
                        .child(
                            Button::new("plugin-folder")
                                .outline()
                                .small()
                                .icon(IconName::FolderOpen)
                                .tooltip("Choose a folder…")
                                .on_click(move |_, window, cx| {
                                    let _ = view
                                        .update(cx, |view, cx| view.choose_plugin(window, cx));
                                }),
                        ),
                )
        })
        .keywords(words);

        let replaces = self.plugins.replaces.clone();
        let replaces_item = SettingsItem::new(move |_, cx| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Replaces",
                    "Optional. The tools of rumbo's its extensions may take the place of, separated by commas. Left empty, none is replaced, and rumbo says so if the plugin needs it.",
                    cx,
                ))
                .child(
                    div()
                        .w(rems_from_px(CONTROL_WIDTH + 80.))
                        .flex_shrink_0()
                        .child(Input::new(&replaces).small()),
                )
        })
        .keywords(words);

        let ready = !self.plugins.source.read(cx).value().trim().is_empty();
        let add_item = SettingsItem::new(move |_, cx| {
            let view = view.clone();
            let saying = match (&busy, ready) {
                (Some(doing), _) => h_flex()
                    .gap_2()
                    .child(Spinner::new().xsmall())
                    .child(note(doing, cx)),
                (None, true) => {
                    h_flex().child(note("rumbo reads what it brings, and says so.", cx))
                }
                (None, false) => h_flex().child(note("Say where it is to add it.", cx)),
            };

            h_flex().gap_4().justify_between().child(saying).child(
                Button::new("plugin-add")
                    .primary()
                    .small()
                    .icon(IconName::Plus)
                    .label("Add")
                    .disabled(!ready || busy.is_some())
                    .on_click(move |_, _, cx| {
                        let _ = view.update(cx, |view, cx| view.add_plugin(cx));
                    }),
            )
        })
        .keywords(words);

        page.group(
            SettingsGroup::new()
                .title("Add a Plugin")
                .description("A plugin brings rumbo providers, front ends, extensions, and skills at once. What it brings shows on their pages once it is added.")
                .item(source_item)
                .item(replaces_item)
                .item(add_item),
        )
    }

    /// The card of one plugin: where it is from, what can be done with it,
    /// and, opened, what it brings.
    fn plugin_group(&self, plugin: &Plugin, cx: &mut Context<Self>) -> SettingsGroup {
        let view = cx.weak_entity();
        let name = plugin.name.clone();
        let details = self.plugins.details.get(&name).cloned();
        let is_open = details.is_some();
        let busy = self.plugins.busy.is_some();
        let updates = plugin.updates();
        let removable = !plugin.is_built_in();
        let origin = match plugin.is_built_in() {
            true => "Built into rumbo. It is always there.".to_string(),
            false => format!("From {}", plugin.origin),
        };

        let about = plugin.about.clone();
        let acting = name.clone();
        let actions = SettingsItem::new(move |_, cx| {
            let name = acting.clone();
            let mut buttons = h_flex().flex_shrink_0().gap_1p5();

            let showing = (view.clone(), name.clone());

            buttons = buttons.child(
                Button::new(element_id("plugin-details", &name))
                    .outline()
                    .small()
                    .label(match is_open {
                        true => "Hide Details",
                        false => "Details",
                    })
                    .tooltip("What it brings, as rumbo says it")
                    .on_click(move |_, _, cx| {
                        let _ = showing
                            .0
                            .update(cx, |view, cx| view.toggle_plugin(showing.1.clone(), cx));
                    }),
            );

            if updates {
                let updating = (view.clone(), name.clone());

                buttons = buttons.child(
                    Button::new(element_id("plugin-update", &name))
                        .outline()
                        .small()
                        .icon(IconName::RefreshCw)
                        .label("Update")
                        .disabled(busy)
                        .tooltip("Bring it up to date from its address")
                        .on_click(move |_, _, cx| {
                            let _ = updating.0.update(cx, |view, cx| {
                                view.work_on_plugins(Work::Update(updating.1.clone()), cx)
                            });
                        }),
                );
            }

            if removable {
                let removing = (view.clone(), name.clone());

                buttons = buttons.child(
                    Button::new(element_id("plugin-remove", &name))
                        .ghost()
                        .small()
                        .icon(IconName::Trash)
                        .disabled(busy)
                        .tooltip("Remove it, with what it brings…")
                        .on_click(move |_, window, cx| {
                            let _ = removing.0.update(cx, |view, cx| {
                                view.remove_plugin(removing.1.clone(), window, cx)
                            });
                        }),
                );
            }

            h_flex()
                .gap_4()
                .justify_between()
                .child(named(&name, &[&about, &origin], cx))
                .child(buttons)
        })
        .keywords([
            plugin.name.clone(),
            plugin.about.clone(),
            plugin.origin.clone(),
        ]);

        let mut group = SettingsGroup::new().item(actions);

        if let Some(details) = details {
            group = group.item(
                SettingsItem::new(move |_, cx| said(&details, cx)).keywords([plugin.name.clone()]),
            );
        }

        group
    }
}

/// A folder as the field holds it.
fn shown(folder: PathBuf) -> String {
    folder.display().to_string()
}
