//! The settings, shown in place of the work: the window's preferences,
//! which it keeps itself, and its keys; and rumbo's configuration, which
//! is asked of the host of the project shown, and its plugins, which are
//! asked of rumbo's command line. rumbo keeps its configuration the same
//! for every project, so any host answers for all.
//!
//! Nothing is left for the person to guess. Each setting of rumbo's, of a
//! provider, of an extension, and of the session shown is a row made of
//! what the host's `-values` functions list (`crate::changes`): what it
//! is for, the value in force, and every value it takes, with its default
//! and a value typed always among them. A change goes through the host's
//! `-set` function at once, and rumbo checks it before it keeps it, and
//! says why when it does not. What the host says in words, as what applies
//! and where each value comes from, is shown as it says it.

mod files;
mod plugins;
mod programs;
mod rows;
mod window;

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    WeakEntity, Window, div, prelude::FluentBuilder as _,
};
use serde_json::Value as Json;
use ui::{
    ActiveTheme as _, Button, Dialogs, Settings, SettingsGroup, SettingsItem, SettingsPage,
    Sizable as _, Spinner, Toasts, h_flex, v_flex,
};

use super::{OpenProject, SHORTCUTS};
use crate::environment::Environment;
use crate::preferences::Preferences;
use crate::protocol::{self, HostResult, Value};
use crate::workspace::Workspace;

use programs::Programs;
use rows::{Row, Scope};

pub(super) const KEY_CONTEXT: &str = "Settings";

pub(super) enum SettingsEvent {
    /// The person changed a preference of the window.
    Preferences(Preferences),
}

/// What the host answered for a part of the settings.
#[derive(Clone)]
enum Asked<T> {
    Asking,
    Here(T),
    Failed(String),
}

/// What the settings need of the window around them.
pub(super) struct Around {
    /// The workspace whose host is asked; none with no project open.
    pub(super) workspace: Option<Entity<Workspace>>,
    /// The rumbo whose command line says its plugins, and what it runs in.
    pub(super) rumbo: PathBuf,
    pub(super) environment: Environment,
    /// The window's dialogs and notifications.
    pub(super) dialogs: Entity<Dialogs>,
    pub(super) toasts: Entity<Toasts>,
}

pub(super) struct SettingsView {
    workspace: Option<WeakEntity<Workspace>>,
    rumbo: PathBuf,
    environment: Environment,
    dialogs: Entity<Dialogs>,
    toasts: Entity<Toasts>,
    preferences: Preferences,
    /// The controls of the window's own preferences.
    window: window::Controls,
    /// Where the preferences are kept, and why they could not be.
    path: Option<PathBuf>,
    problem: Option<String>,
    /// What applies and where it comes from; none when the host does not
    /// say.
    configuration: Option<Asked<String>>,
    /// The providers and the extensions there are, by `Programs`.
    listed: [Option<Asked<Vec<Value>>>; 2],
    /// The settings of rumbo, of the session, and of each program opened,
    /// as rows.
    settings: HashMap<Scope, Asked<Vec<Row>>>,
    /// The providers and the extensions opened to be set up, and what
    /// rumbo reports of each.
    opened: HashMap<(Programs, String), programs::Opened>,
    reports: HashMap<(Programs, String), Asked<String>>,
    /// The fields a provider and an extension are added with.
    adding: [programs::Adding; 2],
    plugins: plugins::Plugins,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl SettingsView {
    pub(super) fn new(
        around: Around,
        preferences: Preferences,
        path: Option<PathBuf>,
        problem: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (controls, mut subscriptions) =
            window::Controls::new(&preferences, &around.environment, window, cx);
        let adding = [
            programs::Adding::new(Programs::Providers, window, cx),
            programs::Adding::new(Programs::Extensions, window, cx),
        ];
        let (plugins, watching) = plugins::Plugins::new(window, cx);

        subscriptions.extend(watching);

        let mut view = SettingsView {
            workspace: around.workspace.map(|workspace| workspace.downgrade()),
            rumbo: around.rumbo,
            environment: around.environment,
            dialogs: around.dialogs,
            toasts: around.toasts,
            preferences,
            window: controls,
            path,
            problem,
            configuration: None,
            listed: [None, None],
            settings: HashMap::new(),
            opened: HashMap::new(),
            reports: HashMap::new(),
            adding,
            plugins,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };

        view.refresh(cx);
        view.refresh_plugins(cx);
        view
    }

    /// Takes what the window changed of the preferences while they show.
    pub(super) fn set_preferences(&mut self, preferences: Preferences, cx: &mut Context<Self>) {
        self.window.show(&preferences, cx);
        self.preferences = preferences;
        cx.notify();
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    /// Asks the host again what the settings show, after a change. What was
    /// shown stays until the new answer comes.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        let configuration = self.ask(protocol::FUNCTION_CONFIG, None, cx, |view, answer, _, _| {
            view.configuration = Some(asked(answer.map(|result| result.text)));
        });

        waiting(&mut self.configuration, configuration);

        for kind in Programs::ALL {
            let asking = self.ask(kind.list(), None, cx, move |view, answer, window, cx| {
                view.listed_programs(kind, answer.map(|result| result.values), window, cx);
            });

            waiting(&mut self.listed[kind as usize], asking);
        }

        // The settings of rumbo and of the session always show; those of a
        // program, and what rumbo reports of it, while it is opened.
        let mut scopes = vec![Scope::System, Scope::Session];

        scopes.extend(
            self.opened
                .keys()
                .map(|(kind, name)| Scope::Program(*kind, name.clone())),
        );

        for scope in scopes {
            self.ask_settings(scope, cx);
        }

        let reported: Vec<(Programs, String)> = self.opened.keys().cloned().collect();

        for (kind, name) in reported {
            self.ask_report(kind, name, cx);
        }
    }

    /// Asks the host's function `name`, and gives its answer to `take`.
    /// False when there is no host to ask, or it does not offer it.
    fn ask(
        &self,
        name: &str,
        params: Option<Json>,
        cx: &mut Context<Self>,
        take: impl FnOnce(&mut Self, Result<HostResult, String>, &mut Window, &mut Context<Self>)
        + 'static,
    ) -> bool {
        let Some(workspace) = self.workspace.as_ref().and_then(WeakEntity::upgrade) else {
            return false;
        };

        let view = cx.weak_entity();

        workspace.update(cx, |workspace, _| {
            workspace.ask_host(
                name,
                params,
                Box::new(move |answer, window, cx| {
                    let _ = view.update(cx, |view, cx| {
                        take(view, answer, window, cx);
                        cx.notify();
                    });
                }),
            )
        })
    }

    /// Whether the host of the project shown offers a function.
    fn offers(&self, name: &str, cx: &App) -> bool {
        self.workspace
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .is_some_and(|workspace| workspace.read(cx).offers(name))
    }

    /// Changes a preference of the window, which the shell keeps.
    fn prefer(view: &WeakEntity<Self>, change: impl FnOnce(&mut Preferences), cx: &mut App) {
        let _ = view.update(cx, |view, cx| view.preferred(change, cx));
    }

    fn preferred(&mut self, change: impl FnOnce(&mut Preferences), cx: &mut Context<Self>) {
        change(&mut self.preferences);
        cx.emit(SettingsEvent::Preferences(self.preferences.clone()));
        cx.notify();
    }

    fn keys_page(&self) -> SettingsPage {
        let items = SHORTCUTS.iter().map(|(keys, does)| {
            SettingsItem::new(move |_, cx| {
                h_flex()
                    .gap_4()
                    .justify_between()
                    .child(div().text_sm().child(does.to_string()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_family(cx.theme().mono_family.clone())
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .border_1()
                            .border_color(cx.theme().colors.border)
                            .bg(cx.theme().colors.background)
                            .child(keys.to_string()),
                    )
            })
            .keywords([keys.to_string(), does.to_string()])
        });

        SettingsPage::new("Keyboard").group(
            SettingsGroup::new()
                .title("Shortcuts")
                .description("Every key works wherever the keyboard is in the window, unless a field needs it.")
                .items(items),
        )
    }

    /// The session shown: the provider and the model it uses, and each
    /// option of its provider, which the session keeps over what is set
    /// for the provider.
    fn session_page(&self, cx: &mut Context<Self>) -> SettingsPage {
        let page = SettingsPage::new("This Session");

        let Some(workspace) = self.workspace.as_ref().and_then(WeakEntity::upgrade) else {
            return page.group(unreachable());
        };

        let using = workspace.read(cx).model_shown();
        let picking = workspace.downgrade();
        let model = SettingsItem::new(move |_, cx| {
            let picking = picking.clone();

            h_flex()
                .gap_4()
                .justify_between()
                .child(described(
                    "Provider and model",
                    &format!("The session uses {using}. Its next tasks use what you choose; one in progress goes on with what it started with."),
                    cx,
                ))
                .child(
                    Button::new("session-model")
                        .outline()
                        .small()
                        .label("Choose…")
                        .on_click(move |_, _, cx| {
                            let _ = picking.update(cx, |workspace, cx| workspace.pick(cx));
                        }),
                )
        })
        .keywords(["provider", "model", "session"]);

        page.group(
            SettingsGroup::new()
                .title("Model")
                .description("What the session shown works with. The session keeps it, over what is set for rumbo and for the provider.")
                .item(model),
        )
        .group(
            SettingsGroup::new()
                .title("Options")
                .description("The options of the session's provider. Default gives one back to what is set for the provider.")
                .items(self.setting_items(&Scope::Session, "The session's provider describes no options.", cx)),
        )
    }

    /// rumbo itself: each of its settings, and under them what applies and
    /// where each value comes from, as rumbo says it.
    fn system_page(&self, cx: &mut Context<Self>) -> SettingsPage {
        let page = SettingsPage::new("rumbo");

        if self.workspace.is_none() {
            return page.group(unreachable());
        }

        let shown = self.configuration.clone();
        let in_force = SettingsItem::new(move |_, cx| match &shown {
            Some(answer) => said(answer, cx),
            None => note("This rumbo does not show its configuration.", cx).into_any_element(),
        })
        .keywords(["settings", "configuration", "in force", "config", "applies"]);

        page.group(
            SettingsGroup::new()
                .title("Settings")
                .description("The same for every project and session. A change applies to the runs that start after it; the default provider and the front end, from rumbo's next start.")
                .items(self.setting_items(&Scope::System, "This rumbo lists no settings.", cx)),
        )
        .group(
            SettingsGroup::new()
                .title("What Applies")
                .description("What is set and what applies here, the session shown first, each value with where it comes from.")
                .item(in_force),
        )
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle_plugins(window, cx);

        let pages = [
            self.window_page(cx),
            self.files_page(cx),
            self.session_page(cx),
            self.system_page(cx),
            self.programs_page(Programs::Providers, cx),
            self.programs_page(Programs::Extensions, cx),
            self.plugins_page(cx),
            self.keys_page(),
        ];

        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .child(Settings::new("settings").pages(pages))
    }
}

/// The choice a group of one checked gives, of `choices` in its order.
fn chosen<T: Copy>(choices: &[T], checks: &[bool]) -> Option<T> {
    checks
        .iter()
        .position(|checked| *checked)
        .and_then(|index| choices.get(index).copied())
}

/// An answer, once the host gave it.
fn asked<T>(answer: Result<T, String>) -> Asked<T> {
    match answer {
        Ok(value) => Asked::Here(value),
        Err(problem) => Asked::Failed(problem),
    }
}

/// A list that is not here yet, or could not be had, said as words are.
fn unlisted<T>(answer: &Asked<T>) -> Asked<String> {
    match answer {
        Asked::Failed(problem) => Asked::Failed(problem.clone()),
        _ => Asked::Asking,
    }
}

/// Records what is being asked: nothing when it could not be asked, and
/// what was shown before until the answer comes.
fn waiting<T>(shown: &mut Option<Asked<T>>, asking: bool) {
    if !asking {
        *shown = None;
    } else if shown.is_none() {
        *shown = Some(Asked::Asking);
    }
}

/// What the host said, as it said it, or that it is being asked.
fn said(answer: &Asked<String>, cx: &App) -> AnyElement {
    match answer {
        Asked::Asking => h_flex()
            .gap_2()
            .child(Spinner::new().xsmall())
            .child(note("Asking rumbo", cx))
            .into_any_element(),

        Asked::Here(text) => div()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().colors.border)
            .bg(cx.theme().colors.background)
            .font_family(cx.theme().mono_family.clone())
            .text_xs()
            .child(text.clone())
            .into_any_element(),

        Asked::Failed(problem) => div()
            .text_sm()
            .text_color(cx.theme().colors.danger)
            .child(problem.clone())
            .into_any_element(),
    }
}

/// An id for a control of one row, such as a provider's.
fn element_id(control: &str, row: &str) -> ElementId {
    ElementId::Name(format!("{control}-{row}").into())
}

/// A title with what it is for below it.
fn described(title: &str, description: &str, cx: &App) -> impl IntoElement {
    v_flex()
        .min_w_0()
        .gap_0p5()
        .child(div().text_sm().child(title.to_string()))
        .when(!description.is_empty(), |column| {
            column.child(note(description, cx))
        })
}

/// The name of a thing there is, such as a provider, with what is known
/// of it below, a line each.
fn named(name: &str, known: &[&str], cx: &App) -> impl IntoElement {
    v_flex()
        .min_w_0()
        .gap_0p5()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name.to_string()),
        )
        .children(
            known
                .iter()
                .filter(|line| !line.is_empty())
                .map(|line| note(line, cx)),
        )
}

fn note(text: &str, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().colors.muted_foreground)
        .child(text.to_string())
}

/// What a page of rumbo's says with no project open, with the way to
/// open one.
fn unreachable() -> SettingsGroup {
    SettingsGroup::new().item(SettingsItem::new(|_, cx| {
        h_flex()
            .gap_4()
            .justify_between()
            .child(described(
                "No project is open",
                "rumbo's settings are asked of the rumbo working in a project, and are the same for all of them. Open any project to see and change them.",
                cx,
            ))
            .child(
                Button::new("settings-open-project")
                    .primary()
                    .small()
                    .label("Open Project…")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenProject), cx)),
            )
    }))
}
