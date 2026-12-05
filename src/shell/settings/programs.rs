//! The providers and the extensions: the programs rumbo starts, which are
//! listed, set up, added, and removed the same way, each through its own
//! functions of the host. Each program has a card of its own, with what
//! can be done with it in view; opened, it shows every setting it takes
//! as a row, what it offers to do, and what rumbo reports of it.

use gpui::{
    AppContext as _, Context, Entity, ParentElement as _, Styled as _, Subscription, WeakEntity,
    Window, div, prelude::FluentBuilder as _,
};
use serde_json::{Map, Value as Json, json};
use ui::{
    Button, IconName, Input, InputEvent, InputState, SettingsGroup, SettingsItem, SettingsPage,
    Sizable as _, h_flex, rems_from_px, v_flex,
};

use super::rows::{CONTROL_WIDTH, Scope};
use super::{
    Asked, SettingsView, asked, described, element_id, named, note, said, unlisted, unreachable,
};
use crate::changes;
use crate::commands;
use crate::protocol::{self, Value};

/// How many commands of other programs a new one is offered to start as.
const SUGGESTED: usize = 6;

/// The programs rumbo starts that the settings set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Programs {
    Providers,
    Extensions,
}

impl Programs {
    pub(super) const ALL: [Programs; 2] = [Programs::Providers, Programs::Extensions];

    fn title(self) -> &'static str {
        match self {
            Programs::Providers => "Providers",
            Programs::Extensions => "Extensions",
        }
    }

    /// What one of them is called.
    fn one(self) -> &'static str {
        match self {
            Programs::Providers => "provider",
            Programs::Extensions => "extension",
        }
    }

    /// The parameter that names one in the host's functions.
    pub(super) fn param(self) -> &'static str {
        self.one()
    }

    pub(super) fn list(self) -> &'static str {
        match self {
            Programs::Providers => protocol::FUNCTION_PROVIDERS,
            Programs::Extensions => protocol::FUNCTION_EXTENSIONS,
        }
    }

    fn show(self) -> &'static str {
        match self {
            Programs::Providers => protocol::FUNCTION_PROVIDER_SHOW,
            Programs::Extensions => protocol::FUNCTION_EXTENSION_SHOW,
        }
    }

    pub(super) fn set(self) -> &'static str {
        match self {
            Programs::Providers => protocol::FUNCTION_PROVIDER_SET,
            Programs::Extensions => protocol::FUNCTION_EXTENSION_SET,
        }
    }

    pub(super) fn values(self) -> &'static str {
        match self {
            Programs::Providers => protocol::FUNCTION_PROVIDER_VALUES,
            Programs::Extensions => protocol::FUNCTION_EXTENSION_VALUES,
        }
    }

    fn add(self) -> &'static str {
        match self {
            Programs::Providers => protocol::FUNCTION_PROVIDER_ADD,
            Programs::Extensions => protocol::FUNCTION_EXTENSION_ADD,
        }
    }

    fn rm(self) -> &'static str {
        match self {
            Programs::Providers => protocol::FUNCTION_PROVIDER_RM,
            Programs::Extensions => protocol::FUNCTION_EXTENSION_RM,
        }
    }

    /// What they are, and how one is added.
    fn about(self) -> &'static str {
        match self {
            Programs::Providers => {
                "A provider is the program that talks to a model. rumbo and its plugins bring some; register another with a name and the command that starts it. rumbo starts it to see that it works before it keeps it."
            }
            Programs::Extensions => {
                "An extension is a program that gives the model tools and offers commands of its own. Plugins bring some; register another with a name and the command that starts it. rumbo starts it with the others to see that it works before it keeps it."
            }
        }
    }

    fn none(self) -> &'static str {
        match self {
            Programs::Providers => {
                "rumbo has no provider yet. Add one below, or add a plugin that brings one."
            }
            Programs::Extensions => {
                "rumbo has no extension yet. Add one below, or add a plugin that brings one."
            }
        }
    }

    /// What a change to a field its list does not hold looks like.
    fn field(self) -> &'static str {
        match self {
            Programs::Providers => "model=name",
            Programs::Extensions => "name=value",
        }
    }

    fn no_settings(self) -> &'static str {
        match self {
            Programs::Providers => {
                "This provider lists nothing to set. A field of its configuration can still be set by its name, below."
            }
            Programs::Extensions => {
                "This extension lists nothing to set. A field of its configuration can still be set by its name, below."
            }
        }
    }
}

/// A program opened to be set up: where a field its list does not hold is
/// set, as `name=value`.
pub(super) struct Opened {
    field: Entity<InputState>,
    _subscription: Subscription,
}

/// The fields a program is added with.
pub(super) struct Adding {
    name: Entity<InputState>,
    command: Entity<InputState>,
    /// An extension's configuration, as JSON, and the tools of rumbo's it
    /// takes the place of; a provider has neither.
    config: Option<Entity<InputState>>,
    replaces: Option<Entity<InputState>>,
    _subscriptions: Vec<Subscription>,
}

impl Adding {
    pub(super) fn new(kind: Programs, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let mut subscriptions = Vec::new();
        let mut field = |placeholder: &'static str, cx: &mut Context<SettingsView>| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));

            // The Add button follows what the fields hold, and Enter in any
            // of them adds.
            subscriptions.push(
                cx.subscribe(&field, move |view, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => cx.notify(),
                    InputEvent::Submit => view.add_program(kind, cx),
                    _ => {}
                }),
            );

            field
        };

        let (name, command) = match kind {
            Programs::Providers => (
                field("my-provider", cx),
                field("python3 /path/to/provider.py", cx),
            ),
            Programs::Extensions => (
                field("my-extension", cx),
                field("python3 /path/to/extension.py", cx),
            ),
        };
        let (config, replaces) = match kind {
            Programs::Providers => (None, None),
            Programs::Extensions => (
                Some(field(r#"{"url": "https://example.com/mcp"}"#, cx)),
                Some(field("None", cx)),
            ),
        };

        Adding {
            name,
            command,
            config,
            replaces,
            _subscriptions: subscriptions,
        }
    }

    /// The parameters of the function that adds, from what the fields
    /// hold; none while the name or the command is missing.
    fn params(&self, cx: &gpui::App) -> Option<Json> {
        let held = |field: &Entity<InputState>| field.read(cx).value().trim().to_string();
        let optional = |field: &Option<Entity<InputState>>| {
            field.as_ref().map(held).filter(|held| !held.is_empty())
        };

        added(
            &held(&self.name),
            &held(&self.command),
            optional(&self.config),
            optional(&self.replaces),
        )
    }

    fn clear(&self, window: &mut Window, cx: &mut Context<SettingsView>) {
        let fields = [
            Some(&self.name),
            Some(&self.command),
            self.config.as_ref(),
            self.replaces.as_ref(),
        ];

        for field in fields.into_iter().flatten() {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }
}

/// The parameters a program is added with; none while its name or its
/// command is missing. What is optional is left out while it is empty.
fn added(
    name: &str,
    command: &str,
    config: Option<String>,
    replaces: Option<String>,
) -> Option<Json> {
    if name.is_empty() || command.is_empty() {
        return None;
    }

    let mut params = Map::new();

    params.insert("name".into(), json!(name));
    params.insert("command".into(), json!(command));

    if let Some(config) = config {
        params.insert("config".into(), json!(config));
    }

    if let Some(replaces) = replaces {
        params.insert("replaces".into(), json!(replaces));
    }

    Some(Json::Object(params))
}

impl SettingsView {
    /// Takes the list of the programs of a kind the host answered. One
    /// just added leaves the fields it was added with empty for the next,
    /// and one that is gone is opened no more.
    pub(super) fn listed_programs(
        &mut self,
        kind: Programs,
        answer: Result<Vec<Value>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Ok(programs) = &answer {
            let has = |name: &str| programs.iter().any(|program| program.value == name);
            let adding = &self.adding[kind as usize];
            let name = adding.name.read(cx).value().trim().to_string();

            if !name.is_empty() && has(&name) {
                adding.clear(window, cx);
            }

            self.opened.retain(|(of, name), _| *of != kind || has(name));
            self.reports
                .retain(|(of, name), _| *of != kind || has(name));
        }

        self.listed[kind as usize] = Some(asked(answer));
    }

    /// Asks rumbo what it reports of a program, which it starts for it.
    pub(super) fn ask_report(&mut self, kind: Programs, name: String, cx: &mut Context<Self>) {
        let key = (kind, name.clone());
        let reported = key.clone();

        let asking = self.ask(
            kind.show(),
            Some(json!({ kind.param(): name })),
            cx,
            move |view, answer, _, _| {
                view.reports
                    .insert(reported, asked(answer.map(|result| result.text)));
            },
        );

        match asking {
            true => {
                self.reports.entry(key).or_insert(Asked::Asking);
            }
            false => {
                self.reports.remove(&key);
            }
        }
    }

    /// Opens a program to be set up, or puts it away again.
    fn toggle(
        &mut self,
        kind: Programs,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = (kind, name.clone());

        if self.opened.remove(&key).is_some() {
            cx.notify();

            return;
        }

        let field = cx.new(|cx| InputState::new(window, cx).placeholder(kind.field()));
        let setting = key.clone();
        let subscription =
            cx.subscribe(&field, move |view, _, event: &InputEvent, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::Submit => view.set_field(&setting, cx),
                _ => {}
            });

        self.opened.insert(
            key,
            Opened {
                field,
                _subscription: subscription,
            },
        );
        self.ask_settings(Scope::Program(kind, name.clone()), cx);
        self.ask_report(kind, name, cx);
        cx.notify();
    }

    /// Sends the change typed for a program, as `name=value`.
    fn set_field(&mut self, key: &(Programs, String), cx: &mut Context<Self>) {
        let Some(opened) = self.opened.get(key) else {
            return;
        };

        let change = opened.field.read(cx).value().trim().to_string();

        if !change.contains('=') {
            return;
        }

        let (kind, name) = key;

        self.change(
            kind.set(),
            json!({ kind.param(): name, "change": change }),
            cx,
        );
    }

    /// Adds the program the fields describe.
    fn add_program(&mut self, kind: Programs, cx: &mut Context<Self>) {
        if let Some(params) = self.adding[kind as usize].params(cx) {
            self.change(kind.add(), params, cx);
        }
    }

    /// The provider rumbo starts with when none is asked for, when its
    /// settings say it.
    fn default_provider(&self) -> Option<Option<String>> {
        match self.settings.get(&Scope::System) {
            Some(Asked::Here(rows)) => rows
                .iter()
                .map(|row| row.setting())
                .find(|setting| setting.name == protocol::SETTING_DEFAULT_PROVIDER)
                .map(|setting| setting.current.clone()),
            _ => None,
        }
    }

    pub(super) fn programs_page(&self, kind: Programs, cx: &mut Context<Self>) -> SettingsPage {
        let mut page = SettingsPage::new(kind.title());

        let Some(workspace) = self.workspace.as_ref().and_then(WeakEntity::upgrade) else {
            return page.group(unreachable());
        };

        let listed = match &self.listed[kind as usize] {
            Some(Asked::Here(listed)) => listed.clone(),

            Some(waiting) => {
                let waiting = unlisted(waiting);

                return page.group(
                    SettingsGroup::new().item(SettingsItem::new(move |_, cx| said(&waiting, cx))),
                );
            }

            None => {
                return page.group(SettingsGroup::new().item(SettingsItem::new(move |_, cx| {
                    note("This rumbo does not list them.", cx)
                })));
            }
        };

        if listed.is_empty() {
            page = page.group(
                SettingsGroup::new().item(SettingsItem::new(move |_, cx| note(kind.none(), cx))),
            );
        }

        let in_use = match kind {
            Programs::Providers => Some(workspace.read(cx).provider_name()),
            Programs::Extensions => None,
        };
        let default = match kind {
            Programs::Providers => self.default_provider(),
            Programs::Extensions => None,
        };

        for program in &listed {
            let used = in_use.as_deref() == Some(program.value.as_str());
            let is_default = default
                .as_ref()
                .is_some_and(|default| default.as_deref() == Some(program.value.as_str()));

            page = page.group(self.program_group(
                kind,
                program,
                used,
                default.is_some() && !is_default,
                is_default,
                cx,
            ));
        }

        page.group(self.adding_group(kind, &listed, cx))
    }

    /// The card of one program: what can be done with it, and, opened,
    /// everything it takes.
    fn program_group(
        &self,
        kind: Programs,
        program: &Value,
        used: bool,
        can_default: bool,
        is_default: bool,
        cx: &mut Context<Self>,
    ) -> SettingsGroup {
        let name = program.value.clone();
        let key = (kind, name.clone());
        let opened = self.opened.get(&key);
        let is_open = opened.is_some();
        let view = cx.weak_entity();
        let workspace = self.workspace.clone();

        let mut marks = Vec::new();

        if used {
            marks.push("The session shown uses it");
        }

        if is_default {
            marks.push("New sessions start with it");
        }

        let state = marks.join(" · ");
        let command = program.description.clone();
        let starts = match command.is_empty() {
            true => String::new(),
            false => format!("Starts as {command}"),
        };
        let can_use =
            kind == Programs::Providers && !used && self.offers(protocol::FUNCTION_USE, cx);
        let can_remove = self.offers(kind.rm(), cx);
        let can_set = self.offers(kind.set(), cx) || self.offers(kind.show(), cx);

        let acting = name.clone();
        let actions = SettingsItem::new(move |_, cx| {
            let name = acting.clone();
            let buttons = h_flex().flex_shrink_0().gap_1p5();

            let using = (workspace.clone(), name.clone());
            let buttons = buttons.when(can_use, |buttons| {
                buttons.child(
                    Button::new(element_id("use", &name))
                        .outline()
                        .small()
                        .label("Use in This Session…")
                        .tooltip("Choose its model for the session shown")
                        .on_click(move |_, window, cx| {
                            let Some(workspace) = using.0.as_ref().and_then(WeakEntity::upgrade)
                            else {
                                return;
                            };

                            let given = [("provider", using.1.clone())];

                            workspace.update(cx, |workspace, cx| {
                                workspace.offer(protocol::FUNCTION_USE, &given, true, window, cx)
                            });
                        }),
                )
            });

            let defaulting = (view.clone(), name.clone());
            let buttons = buttons.when(can_default, |buttons| {
                buttons.child(
                    Button::new(element_id("default", &name))
                        .outline()
                        .small()
                        .label("Make Default")
                        .tooltip("What rumbo starts a new session with")
                        .on_click(move |_, _, cx| {
                            let change =
                                format!("{}={}", protocol::SETTING_DEFAULT_PROVIDER, defaulting.1);

                            let _ = defaulting.0.update(cx, |view, cx| {
                                view.change(
                                    protocol::FUNCTION_SYSTEM_SET,
                                    json!({ "change": change }),
                                    cx,
                                )
                            });
                        }),
                )
            });

            let toggling = (view.clone(), name.clone());
            let buttons = buttons.when(can_set, |buttons| {
                buttons.child(
                    Button::new(element_id("configure", &name))
                        .small()
                        .map(|button| match is_open {
                            true => button.primary().label("Done"),
                            false => button.outline().label("Configure"),
                        })
                        .on_click(move |_, window, cx| {
                            let _ = toggling.0.update(cx, |view, cx| {
                                view.toggle(kind, toggling.1.clone(), window, cx)
                            });
                        }),
                )
            });

            let removing = (workspace.clone(), name.clone());
            let buttons = buttons.when(can_remove, |buttons| {
                buttons.child(
                    Button::new(element_id("remove", &name))
                        .ghost()
                        .small()
                        .icon(IconName::Trash)
                        .tooltip("Remove its registration and what was set for it…")
                        .on_click(move |_, window, cx| {
                            let Some(workspace) = removing.0.as_ref().and_then(WeakEntity::upgrade)
                            else {
                                return;
                            };

                            let given = [(kind.param(), removing.1.clone())];

                            workspace.update(cx, |workspace, cx| {
                                workspace.offer(kind.rm(), &given, false, window, cx)
                            });
                        }),
                )
            });

            h_flex()
                .gap_4()
                .justify_between()
                .child(named(&name, &[&state, &starts], cx))
                .child(buttons)
        })
        .keywords([name.clone(), command.clone(), kind.one().to_string()]);

        let mut group = SettingsGroup::new().item(actions);

        let Some(opened) = opened else {
            return group;
        };

        let scope = Scope::Program(kind, name.clone());

        group = group.items(self.setting_items(&scope, kind.no_settings(), cx));

        // A field its list does not hold, by its name.
        let field = opened.field.clone();
        let ready = field.read(cx).value().contains('=');
        let setting = (cx.weak_entity(), key.clone());
        let other = SettingsItem::new(move |_, cx| {
            let setting = setting.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Another field",
                    "Any field of its configuration, as name=value. An empty value takes the field out.",
                    cx,
                ))
                .child(
                    h_flex()
                        .w(rems_from_px(CONTROL_WIDTH))
                        .flex_shrink_0()
                        .gap_1()
                        .child(div().flex_1().min_w_0().child(Input::new(&field).small()))
                        .child(
                            Button::new(element_id("set", &setting.1.1))
                                .outline()
                                .small()
                                .label("Set")
                                .disabled(!ready)
                                .on_click(move |_, _, cx| {
                                    let _ = setting
                                        .0
                                        .update(cx, |view, cx| view.set_field(&setting.1, cx));
                                }),
                        ),
                )
        })
        .keywords([name.clone(), "field".to_string(), "configuration".to_string()]);

        if self.offers(kind.set(), cx) {
            group = group.item(other);
        }

        // What it offers to do, when the session shown has it started.
        let offering = match kind {
            Programs::Providers => used.then_some(None),
            Programs::Extensions => Some(Some(name.clone())),
        };
        let offered = match (
            &offering,
            self.workspace.as_ref().and_then(WeakEntity::upgrade),
        ) {
            (Some(extension), Some(workspace)) => {
                workspace.read(cx).offered_by(extension.as_deref())
            }
            _ => Vec::new(),
        };

        if !offered.is_empty() {
            let workspace = self.workspace.clone();
            let extension = offering.flatten();
            let id = name.clone();

            let offers = SettingsItem::new(move |_, cx| {
                let buttons = offered.iter().map(|function| {
                    let running = (workspace.clone(), extension.clone(), function.clone());

                    Button::new(element_id(&format!("offer-{}", function.name), &id))
                        .outline()
                        .small()
                        .label(commands::capitalized(&function.name))
                        .when(!function.description.is_empty(), |button| {
                            button.tooltip(function.description.clone())
                        })
                        .on_click(move |_, window, cx| {
                            let Some(workspace) = running.0.as_ref().and_then(WeakEntity::upgrade)
                            else {
                                return;
                            };

                            workspace.update(cx, |workspace, cx| {
                                workspace.run_offered(
                                    running.1.clone(),
                                    running.2.clone(),
                                    window,
                                    cx,
                                )
                            });
                        })
                });

                v_flex()
                    .gap_2()
                    .child(described(
                        "What it offers",
                        "What it can do for you, as the commands of Ctrl-P. Each asks for what it needs.",
                        cx,
                    ))
                    .child(h_flex().flex_wrap().gap_1p5().children(buttons))
            })
            .keywords([name.clone(), "commands".to_string()]);

            group = group.item(offers);
        }

        if let Some(report) = self.reports.get(&key).cloned() {
            let report = SettingsItem::new(move |_, cx| {
                v_flex()
                    .gap_2()
                    .child(described(
                        "What rumbo reports",
                        "Each of its settings with where its value comes from, and what it gives.",
                        cx,
                    ))
                    .child(said(&report, cx))
            })
            .keywords([name.clone()]);

            group = group.item(report);
        }

        group
    }

    /// The card a program is added with: a name and a command, which the
    /// programs there are suggest, and what is optional with what it is
    /// left at.
    fn adding_group(
        &self,
        kind: Programs,
        listed: &[Value],
        cx: &mut Context<Self>,
    ) -> SettingsGroup {
        let group = SettingsGroup::new()
            .title(format!(
                "Add {}",
                match kind {
                    Programs::Providers => "a Provider",
                    Programs::Extensions => "an Extension",
                }
            ))
            .description(kind.about());

        if !self.offers(kind.add(), cx) {
            return group.item(SettingsItem::new(|_, cx| {
                note("This rumbo does not add them from here.", cx)
            }));
        }

        let adding = &self.adding[kind as usize];
        let words = ["add", "register", "new", kind.one()];

        let field = |title: &'static str, about: &'static str, field: &Entity<InputState>| {
            let field = field.clone();

            SettingsItem::new(move |_, cx| {
                h_flex()
                    .gap_4()
                    .justify_between()
                    .child(described(title, about, cx))
                    .child(
                        div()
                            .w(rems_from_px(CONTROL_WIDTH))
                            .flex_shrink_0()
                            .child(Input::new(&field).small()),
                    )
            })
            .keywords(words)
        };

        let name = field(
            "Name",
            "What it is called from then on, in a word.",
            &adding.name,
        );

        // The command, and under it those other programs start with, to
        // start from one of them.
        let command = adding.command.clone();
        let suggested: Vec<(String, String)> = changes::commands(listed)
            .into_iter()
            .take(SUGGESTED)
            .collect();
        let command = SettingsItem::new(move |_, cx| {
            let field = command.clone();
            let suggestions = suggested.iter().map(|(starts, program)| {
                let field = field.clone();
                let starts = starts.clone();

                Button::new(element_id("as", program))
                    .ghost()
                    .small()
                    .label(format!("As {program}"))
                    .tooltip(starts.clone())
                    .on_click(move |_, window, cx| {
                        field.update(cx, |field, cx| {
                            field.set_value(starts.clone(), window, cx);
                            field.focus(window, cx);
                        });
                    })
            });

            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .gap_4()
                        .justify_between()
                        .child(described(
                            "Command",
                            "The program and its arguments, separated by spaces. Start from how another one starts, and change what differs.",
                            cx,
                        ))
                        .child(
                            div()
                                .w(rems_from_px(CONTROL_WIDTH))
                                .flex_shrink_0()
                                .child(Input::new(&command).small()),
                        ),
                )
                .when(!suggested.is_empty(), |column| {
                    column.child(h_flex().flex_wrap().gap_1().children(suggestions))
                })
        })
        .keywords(words);

        let mut group = group.item(name).item(command);

        if let Some(config) = &adding.config {
            group = group.item(field(
                "Configuration",
                "Optional. What it is started with, as a JSON object. Left empty, it starts with none, and each field can be set later.",
                config,
            ));
        }

        if let Some(replaces) = &adding.replaces {
            group = group.item(field(
                "Replaces",
                "Optional. The tools of rumbo's it takes the place of, separated by commas. Left empty, it replaces none.",
                replaces,
            ));
        }

        let ready = adding.params(cx).is_some();
        let view = cx.weak_entity();
        let add = SettingsItem::new(move |_, cx| {
            let view = view.clone();
            let lacks = match ready {
                true => "rumbo starts it to see that it works, and says so.",
                false => "Give it a name and a command to add it.",
            };

            h_flex()
                .gap_4()
                .justify_between()
                .child(note(lacks, cx))
                .child(
                    Button::new(element_id("add", kind.one()))
                        .primary()
                        .small()
                        .icon(IconName::Plus)
                        .label("Add")
                        .disabled(!ready)
                        .on_click(move |_, _, cx| {
                            let _ = view.update(cx, |view, cx| view.add_program(kind, cx));
                        }),
                )
        })
        .keywords(words);

        group.item(add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_added_with_what_was_given_only() {
        assert_eq!(added("", "python3 x.py", None, None), None);
        assert_eq!(added("notes", "", None, None), None);
        assert_eq!(
            added("toy", "python3 toy.py", None, None),
            Some(json!({"name": "toy", "command": "python3 toy.py"}))
        );
        assert_eq!(
            added(
                "notes",
                "python3 notes.py",
                Some(r#"{"dir":"/tmp"}"#.into()),
                Some("bash".into())
            ),
            Some(json!({
                "name": "notes",
                "command": "python3 notes.py",
                "config": r#"{"dir":"/tmp"}"#,
                "replaces": "bash"
            }))
        );
    }
}
