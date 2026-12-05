//! The rows of settings: one for each setting the host lists, with a
//! control that always holds something to choose. A setting with a list
//! of values has a list: its default first, then each value, then a way
//! to type one the list does not hold. A setting that takes what is typed
//! has a field, which holds the value in force, or says it is at its
//! default. Choosing, or Enter in the field, sends the change at once.

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, prelude::FluentBuilder as _,
};
use serde_json::{Value as Json, json};
use ui::{
    Button, IconName, Input, InputEvent, InputState, Select, SelectEvent, SelectItem, SelectState,
    SettingsItem, Sizable as _, Spinner, h_flex, rems_from_px,
};

use super::programs::Programs;
use super::{Asked, SettingsView, described, element_id, note, said};
use crate::changes::{self, Setting};
use crate::commands;
use crate::protocol;
use crate::workspace::Feedback;

/// What a list holds for giving a setting back to its default, and for
/// typing a value. No value a host lists starts so.
const DEFAULT: &str = "\u{0}default";
const TYPE: &str = "\u{0}type";

/// What a list says while the value chosen is one it does not hold, which
/// the host does not say.
const UNLISTED: &str = "A value the list does not hold";

/// A list longer than this can be searched.
const SEARCHED_FROM: usize = 8;

/// How wide a row's control is, in pixels at the interface's own size.
pub(super) const CONTROL_WIDTH: f32 = 260.;

/// Whose settings a row is of: each has a function of the host that lists
/// them, and one that changes one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Scope {
    /// rumbo itself, the same for every session.
    System,
    /// The options of the session shown.
    Session,
    /// A provider or an extension, by its name.
    Program(Programs, String),
}

impl Scope {
    /// The function of the host that lists the changes its settings take.
    fn values(&self) -> &'static str {
        match self {
            Scope::System => protocol::FUNCTION_SYSTEM_VALUES,
            Scope::Session => protocol::FUNCTION_SESSION_VALUES,
            Scope::Program(kind, _) => kind.values(),
        }
    }

    /// The function of the host that makes one of those changes.
    fn set(&self) -> &'static str {
        match self {
            Scope::System => protocol::FUNCTION_SYSTEM_SET,
            Scope::Session => protocol::FUNCTION_SESSION_SET,
            Scope::Program(kind, _) => kind.set(),
        }
    }

    /// What both functions are told besides: the program, for one.
    fn named(&self) -> Option<Json> {
        match self {
            Scope::Program(kind, name) => Some(json!({ kind.param(): name })),
            _ => None,
        }
    }

    /// The parameters of a change.
    fn change(&self, change: String) -> Json {
        match self {
            Scope::Program(kind, name) => json!({ kind.param(): name, "change": change }),
            _ => json!({ "change": change }),
        }
    }

    /// What tells its rows' controls from those of another.
    fn id(&self) -> String {
        match self {
            Scope::System => "system".into(),
            Scope::Session => "session".into(),
            Scope::Program(kind, name) => format!("{}-{name}", kind.param()),
        }
    }
}

/// One setting, with its controls.
pub(super) struct Row {
    setting: Setting,
    /// Its values to choose from, when it has a list of them.
    list: Option<Entity<SelectState>>,
    /// Where its value is typed.
    field: Entity<InputState>,
    /// Whether the field shows in place of the list.
    typing: bool,
    /// The change sent last, so one is not sent twice while rumbo answers.
    sent: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl Row {
    pub(super) fn setting(&self) -> &Setting {
        &self.setting
    }
}

impl SettingsView {
    /// Asks the host for the settings of a scope, to show them as rows.
    /// What showed stays until the answer comes.
    pub(super) fn ask_settings(&mut self, scope: Scope, cx: &mut Context<Self>) {
        let listed = scope.clone();

        let asking = self.ask(
            scope.values(),
            scope.named(),
            cx,
            move |view, answer, window, cx| {
                let settings = answer.map(|result| changes::settings(&result.values));

                view.take_settings(listed, settings, window, cx);
            },
        );

        match asking {
            true => {
                self.settings.entry(scope).or_insert(Asked::Asking);
            }
            false => {
                self.settings.remove(&scope);
            }
        }
    }

    /// Takes the settings the host listed for a scope. A row whose setting
    /// is as it was keeps its controls, and with them what is being typed
    /// in another row while the answer to a change comes; its list goes
    /// back to the value in force, which a change rumbo refused left it
    /// away from.
    fn take_settings(
        &mut self,
        scope: Scope,
        answer: Result<Vec<Setting>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = match answer {
            Ok(settings) => settings,
            Err(problem) => {
                self.settings.insert(scope, Asked::Failed(problem));

                return;
            }
        };

        let mut shown: Vec<Option<Row>> = match self.settings.remove(&scope) {
            Some(Asked::Here(rows)) => rows.into_iter().map(Some).collect(),
            _ => Vec::new(),
        };

        let rows = settings
            .into_iter()
            .enumerate()
            .map(|(index, setting)| {
                let before = shown.get_mut(index).and_then(Option::take);

                match before {
                    Some(mut row) if row.setting == setting => {
                        let value = held(&setting);

                        if let Some(list) = &row.list {
                            list.update(cx, |list, cx| list.set_selected_value(&value, cx));
                        }

                        row.sent = None;
                        row
                    }

                    before => {
                        let row = Self::row(&scope, index, setting, window, cx);

                        // The keyboard stays in a field whose value was
                        // just taken.
                        if before.is_some_and(|before| before.field.read(cx).is_focused(window)) {
                            row.field.update(cx, |field, cx| field.focus(window, cx));
                        }

                        row
                    }
                }
            })
            .collect();

        self.settings.insert(scope, Asked::Here(rows));
    }

    /// The row of one setting of a scope, with its controls.
    fn row(
        scope: &Scope,
        index: usize,
        setting: Setting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Row {
        // A value in force the list does not hold shows typed.
        let typing = !setting.is_typed() && setting.current.is_some() && setting.chosen().is_none();
        let held = match setting.is_typed() || typing {
            true => setting.current.clone().unwrap_or_default(),
            false => String::new(),
        };

        let field = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Default")
                .default_value(held)
        });
        let typed = scope.clone();
        let mut subscriptions =
            vec![
                cx.subscribe(&field, move |view, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Submit | InputEvent::Blur) {
                        view.typed(&typed, index, cx);
                    }
                }),
            ];

        let list = (!setting.is_typed()).then(|| {
            let list = cx.new(|cx| {
                SelectState::new(items(&setting), selected(&setting), window, cx)
                    .searchable(setting.choices.len() > SEARCHED_FROM)
                    .placeholder(UNLISTED)
            });
            let chosen = scope.clone();

            subscriptions.push(cx.subscribe_in(
                &list,
                window,
                move |view, _, event: &SelectEvent, window, cx| {
                    let SelectEvent::Change(value) = event;

                    view.chose(&chosen, index, value, window, cx);
                },
            ));

            list
        });

        Row {
            setting,
            list,
            field,
            typing,
            sent: None,
            _subscriptions: subscriptions,
        }
    }

    fn row_mut(&mut self, scope: &Scope, index: usize) -> Option<&mut Row> {
        match self.settings.get_mut(scope) {
            Some(Asked::Here(rows)) => rows.get_mut(index),
            _ => None,
        }
    }

    /// The person chose in a row's list: the default, a value, or to type
    /// one.
    fn chose(
        &mut self,
        scope: &Scope,
        index: usize,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.row_mut(scope, index) else {
            return;
        };

        // The field starts with the value in force, so leaving it as it is
        // changes nothing.
        if value == TYPE {
            let held = row.setting.current.clone().unwrap_or_default();

            row.typing = true;
            row.field.update(cx, |field, cx| {
                field.set_value(held, window, cx);
                field.focus(window, cx);
            });
            cx.notify();

            return;
        }

        let value = match value == DEFAULT {
            true => "",
            false => value,
        };
        let change = row.setting.change(value);

        self.send(scope, index, change, cx);
    }

    /// The person is done typing in a row's field: what it holds is sent,
    /// when it is not what is in force already.
    fn typed(&mut self, scope: &Scope, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.row_mut(scope, index) else {
            return;
        };

        let value = row.field.read(cx).value().trim().to_string();

        if value == row.setting.current.clone().unwrap_or_default() {
            return;
        }

        let change = row.setting.change(&value);

        self.send(scope, index, change, cx);
    }

    /// Goes back from a row's field to its list.
    fn list_again(&mut self, scope: &Scope, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.row_mut(scope, index) else {
            return;
        };

        let value = held(&row.setting);

        row.typing = false;

        if let Some(list) = &row.list {
            list.update(cx, |list, cx| list.set_selected_value(&value, cx));
        }

        cx.notify();
    }

    /// Sends a row's change to the host, which checks it and says how it
    /// went in a notification; the settings are asked again once it has.
    fn send(&mut self, scope: &Scope, index: usize, change: String, cx: &mut Context<Self>) {
        let Some(row) = self.row_mut(scope, index) else {
            return;
        };

        if row.sent.as_ref() == Some(&change) {
            return;
        }

        row.sent = Some(change.clone());
        self.change(scope.set(), scope.change(change), cx);
    }

    /// Asks the host for a change to what it keeps, by one of its
    /// functions, and says in a notification how it went.
    pub(super) fn change(&self, function: &str, params: Json, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.as_ref().and_then(WeakEntity::upgrade) else {
            return;
        };

        workspace.update(cx, |workspace, cx| {
            workspace.call_host(function, Some(params), Feedback::Toast, cx)
        });
    }

    /// The rows of a scope, as the items of a group of settings; `none` is
    /// what it says when the host lists no setting.
    pub(super) fn setting_items(
        &self,
        scope: &Scope,
        none: &'static str,
        cx: &mut Context<Self>,
    ) -> Vec<SettingsItem> {
        let rows = match self.settings.get(scope) {
            Some(Asked::Here(rows)) => rows,

            Some(Asked::Asking) => {
                return vec![SettingsItem::new(|_, cx| {
                    h_flex()
                        .gap_2()
                        .child(Spinner::new().xsmall())
                        .child(note("Asking rumbo what can be set", cx))
                })];
            }

            Some(Asked::Failed(problem)) => {
                let problem = Asked::Failed(problem.clone());

                return vec![SettingsItem::new(move |_, cx| said(&problem, cx))];
            }

            None => {
                return vec![SettingsItem::new(|_, cx| {
                    note("This rumbo does not list what can be set here.", cx)
                })];
            }
        };

        if rows.is_empty() {
            return vec![SettingsItem::new(move |_, cx| note(none, cx))];
        }

        let view = cx.weak_entity();

        rows.iter()
            .enumerate()
            .map(|(index, row)| {
                let title = row.setting.title();
                let about = commands::capitalized(&row.setting.about);
                let field = row.field.clone();
                let list = row.list.clone();
                let typing = row.typing;
                let id = format!("{}-{}", scope.id(), row.setting.name);
                let scope = scope.clone();
                let view = view.clone();

                let mut keywords = vec![row.setting.name.clone(), title.clone(), about.clone()];

                keywords.extend(
                    row.setting
                        .choices
                        .iter()
                        .map(|choice| choice.name().to_string()),
                );

                SettingsItem::new(move |_, cx| {
                    let control = match (&list, typing) {
                        (Some(list), false) => {
                            div().child(Select::new(list).small()).into_any_element()
                        }

                        // Beside the field, the way back to the list.
                        (Some(_), true) => {
                            let view = view.clone();
                            let scope = scope.clone();

                            h_flex()
                                .gap_1()
                                .child(div().flex_1().min_w_0().child(Input::new(&field).small()))
                                .child(
                                    Button::new(element_id("list", &id))
                                        .ghost()
                                        .small()
                                        .icon(IconName::ChevronsUpDown)
                                        .tooltip("Choose from the list instead")
                                        .on_click(move |_, _, cx| {
                                            let _ = view.update(cx, |view, cx| {
                                                view.list_again(&scope, index, cx)
                                            });
                                        }),
                                )
                                .into_any_element()
                        }

                        (None, _) => div()
                            .child(Input::new(&field).small().cleanable(true))
                            .into_any_element(),
                    };

                    h_flex()
                        .gap_4()
                        .justify_between()
                        .when(about.len() > 80, |row| row.items_start())
                        .child(described(&title, &about, cx))
                        .child(
                            div()
                                .w(rems_from_px(CONTROL_WIDTH))
                                .flex_shrink_0()
                                .child(control),
                        )
                })
                .keywords(keywords)
            })
            .collect()
    }
}

/// What a setting's list holds: its default, each value it takes, and a
/// way to type another.
fn items(setting: &Setting) -> Vec<SelectItem> {
    let back = match setting.back.is_empty() {
        true => "Its own value",
        false => setting.back.as_str(),
    };

    let mut items = vec![
        SelectItem::new(DEFAULT)
            .label("Default")
            .description(back.to_string()),
    ];

    items.extend(setting.choices.iter().map(|choice| {
        SelectItem::new(choice.value.clone())
            .label(choice.name().to_string())
            .description(choice.about.clone())
    }));

    items.push(
        SelectItem::new(TYPE)
            .label("Type a value…")
            .description("One the list does not hold"),
    );

    items
}

/// The item of its list a setting shows: the value in force, or its
/// default while none is; and none of them while the value chosen is one
/// the list does not hold.
fn held(setting: &Setting) -> String {
    match setting.chosen() {
        Some(choice) => choice.value.clone(),
        None if setting.is_unlisted() => String::new(),
        None => DEFAULT.to_string(),
    }
}

/// Where that item is in the list.
fn selected(setting: &Setting) -> Option<usize> {
    let held = held(setting);

    items(setting).iter().position(|item| item.value == held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Value;

    fn listed(value: &str, description: &str) -> Value {
        Value {
            value: value.into(),
            label: String::new(),
            description: description.into(),
        }
    }

    #[test]
    fn a_list_always_holds_the_default_and_a_value_typed() {
        let settings = changes::settings(&[
            listed("computer=on", "in force; gives the model the computer tool"),
            listed("computer=off", "gives the model the computer tool"),
            listed("effort=low", ""),
        ]);

        let held: Vec<String> = items(&settings[0])
            .iter()
            .map(|item| item.label.to_string())
            .collect();

        assert_eq!(held, ["Default", "on", "off", "Type a value…"]);
        assert_eq!(selected(&settings[0]), Some(1));

        // With no value in force, it shows its default.
        assert_eq!(selected(&settings[1]), Some(0));
    }

    #[test]
    fn a_value_the_list_does_not_hold_shows_as_none_of_it() {
        let settings = changes::settings(&[
            listed("model=", "empty: takes it out"),
            listed("model=small", ""),
            listed("model=large", ""),
        ]);

        assert!(settings[0].is_unlisted());
        assert_eq!(selected(&settings[0]), None);
    }

    #[test]
    fn a_change_names_the_program_it_is_of() {
        let provider = Scope::Program(Programs::Providers, "toy".into());

        assert_eq!(
            provider.change("model=big".into()),
            json!({"provider": "toy", "change": "model=big"})
        );
        assert_eq!(provider.named(), Some(json!({"provider": "toy"})));
        assert_eq!(
            Scope::System.change("max_turns=".into()),
            json!({"change": "max_turns="})
        );
        assert_eq!(Scope::Session.named(), None);
    }
}
