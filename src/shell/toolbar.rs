//! The toolbar along the top of the window, which is also its title bar:
//! going back and forward between what was shown, where the window is, what
//! can be done with the session shown, and the commands and the settings,
//! which act on the project shown.

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Rems, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use ui::{
    ActiveTheme as _, BODY, Button, CAPTION, IconName, TitleBar, h_flex, rems_from_px, v_flex,
};

/// How tall the window's bar is: a toolbar of macOS, which is its title bar
/// too.
const TOOLBAR_HEIGHT: Rems = rems_from_px(46.);

use super::{
    CloseSettings, GoBack, GoForward, OpenPalette, OpenSettings, Shell, State, ToggleSidebar,
    folder_name,
};

impl Shell {
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let settings_shown = self.settings.is_some();
        let has_commands = self.selected_workspace().is_some();
        let can_go_back = self.places.can_go_back(|place| self.can_show(place, cx));
        let can_go_forward = self.places.can_go_forward(|place| self.can_show(place, cx));

        let back = Button::new("go-back")
            .ghost()
            .icon(IconName::ChevronLeft)
            .disabled(!can_go_back)
            .tooltip("Back (Alt-Left)")
            .on_click(cx.listener(|this, _, window, cx| this.go_back(&GoBack, window, cx)));

        let forward = Button::new("go-forward")
            .ghost()
            .icon(IconName::ChevronRight)
            .disabled(!can_go_forward)
            .tooltip("Forward (Alt-Right)")
            .on_click(cx.listener(|this, _, window, cx| this.go_forward(&GoForward, window, cx)));

        let commands = Button::new("commands")
            .ghost()
            .icon(IconName::Search)
            .disabled(!has_commands)
            .tooltip(if has_commands {
                "The commands of rumbo and the provider (Ctrl-P)"
            } else {
                "Open a project first: its rumbo says what can be done"
            })
            .on_click(
                cx.listener(|this, _, window, cx| this.open_palette(&OpenPalette, window, cx)),
            );

        let settings =
            if settings_shown {
                Button::new("done")
                    .primary()
                    .label("Done")
                    .tooltip("Back to the work (Escape)")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_settings(&CloseSettings, window, cx)
                    }))
            } else {
                Button::new("settings")
                    .ghost()
                    .icon(IconName::Settings)
                    .tooltip("Settings (Ctrl-,)")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_settings(&OpenSettings, window, cx)
                    }))
            };

        // What can be done with the session shown, which its workspace
        // draws.
        let session_actions = self
            .selected_workspace()
            .filter(|_| !settings_shown)
            .map(|workspace| workspace.update(cx, |workspace, cx| workspace.render_actions(cx)));

        // Over a sidebar that is shown, the bar is in two parts, and the
        // sidebar's has the window's buttons.
        let bar = match self.sidebar_shown() {
            true => TitleBar::new().id("toolbar").inner().pl_2(),
            false => TitleBar::new().id("toolbar"),
        };

        bar.h(TOOLBAR_HEIGHT).child(
            h_flex()
                .flex_1()
                .min_w_0()
                .pr_2()
                .gap_2()
                .justify_between()
                .child(
                    h_flex()
                        .min_w_0()
                        .gap_0p5()
                        .when(!settings_shown && !self.sidebar_shown(), |row| {
                            row.child(self.render_sidebar_toggle(cx))
                        })
                        .child(back)
                        .child(forward)
                        .child(div().min_w_0().pl_2().child(self.render_place(cx))),
                )
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .gap_0p5()
                        .when_some(session_actions, |row, actions| {
                            row.child(actions).child(
                                div()
                                    .mx_1p5()
                                    .w(px(1.))
                                    .h(rems_from_px(16.))
                                    .bg(cx.theme().colors.border),
                            )
                        })
                        .child(commands)
                        .child(settings),
                ),
        )
    }

    /// The part of the window's bar over the sidebar, which has the
    /// window's buttons at its start, then what puts the sidebar away, and
    /// at its end what starts work.
    pub(super) fn render_sidebar_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new()
            .id("sidebar-bar")
            .h(TOOLBAR_HEIGHT)
            .border_b_0()
            .bg(cx.theme().colors.sidebar)
            .child(
                h_flex()
                    .flex_1()
                    .pr_2()
                    .justify_between()
                    .child(self.render_sidebar_toggle(cx))
                    .child(self.render_sidebar_actions(cx)),
            )
    }

    /// The button that shows the sidebar or puts it away.
    fn render_sidebar_toggle(&self, cx: &mut Context<Self>) -> Button {
        Button::new("toggle-sidebar")
            .ghost()
            .icon(IconName::PanelLeft)
            .tooltip("Show or put away the sidebar (Ctrl-B)")
            .on_click(
                cx.listener(|this, _, window, cx| this.toggle_sidebar(&ToggleSidebar, window, cx)),
            )
    }

    /// Where the window is, as a window of macOS titles itself: the
    /// session shown over the project it is of, or the settings.
    fn render_place(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = |title: String, under: Option<String>, cx: &mut Context<Self>| {
            let muted = cx.theme().colors.muted_foreground;

            v_flex()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(BODY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(under.map(|under| {
                    div()
                        .truncate()
                        .text_size(CAPTION)
                        .text_color(muted)
                        .child(under)
                }))
                .into_any_element()
        };

        if self.settings.is_some() {
            return title("Settings".into(), None, cx);
        }

        let Some(project) = self.selected.and_then(|id| self.project(id)) else {
            return div().into_any_element();
        };

        let session = match &project.state {
            State::Working { workspace, .. } => workspace.read(cx).shown_name(),
            State::Starting { .. } => self.opening_name(project, cx),
            _ => None,
        };
        let folder = folder_name(&project.dir);

        match session {
            Some(session) => title(session, Some(folder), cx),
            None => title(folder, None, cx),
        }
    }
}
