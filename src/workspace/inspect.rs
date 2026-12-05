//! The request a turn of the session shown sent the provider
//! (`crate::request`), in a dialog: what each of its parts holds and how
//! much of the request it takes, and under them the request as it was
//! sent, with the turns before and after it a press away. No host says
//! it, so it is asked of rumbo's command line (`crate::sessions`), on a
//! background thread; rumbo rebuilds it from the session's entries.

use std::path::PathBuf;

use gpui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, IntoElement,
    ParentElement as _, Styled as _, Task, Window, div,
};
use ui::{
    ActiveTheme as _, Button, CAPTION, CodeView, CodeViewState, IconName, Sizable as _, Spinner,
    Toast, h_flex, rems_from_px, v_flex,
};

use super::Workspace;
use crate::request::{self, Part};
use crate::sessions;

/// The most of a request shown as text, in bytes; all of it is copied.
const SHOWN: usize = 2 * 1024 * 1024;

/// How tall the request shows, in pixels at the interface's own size.
const HEIGHT: f32 = 340.;

pub(super) struct Inspecting {
    session: String,
    /// The turn asked for; none is the last.
    turn: Option<u64>,
    /// What rumbo printed for it; none while it is asked.
    shown: Option<Result<Shown, String>>,
    code: Entity<CodeViewState>,
    _asking: Option<Task<()>>,
}

/// The request of one turn, read.
struct Shown {
    turn: u64,
    /// How many turns the session has.
    turns: u64,
    parts: Vec<Part>,
    /// The request as rumbo printed it, which is what is copied.
    raw: String,
    /// The request set out to be read, and whether it was cut short.
    pretty: String,
    cut: bool,
}

impl Workspace {
    /// Shows the request of the last turn of the session shown.
    pub(super) fn show_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current.is_empty() || self.blank {
            self.toast(
                Toast::new("This session has sent no request yet: give it a task first"),
                cx,
            );

            return;
        }

        self.inspecting = Some(Inspecting {
            session: self.current.clone(),
            turn: None,
            shown: None,
            code: cx.new(CodeViewState::new),
            _asking: None,
        });
        self.ask_request(None, cx);

        let workspace = cx.weak_entity();
        let dialogs = self.dialogs.clone();

        self.dialogs.update(cx, |opened, cx| {
            opened.open(
                move |dialog, _, cx| {
                    let (title, body, footer) = workspace
                        .update(cx, |this, cx| {
                            (
                                this.request_title(),
                                this.render_request(cx),
                                this.render_request_buttons(&dialogs, cx),
                            )
                        })
                        .unwrap_or_else(|_| {
                            (
                                "Request".into(),
                                div().into_any_element(),
                                div().into_any_element(),
                            )
                        });

                    dialog
                        .title(title)
                        .width(rems_from_px(760.))
                        .child(body)
                        .footer(footer)
                },
                window,
                cx,
            )
        });
    }

    /// Asks rumbo for the request of a turn of the session looked at, the
    /// last one without a turn.
    fn ask_request(&mut self, turn: Option<u64>, cx: &mut Context<Self>) {
        let Some(inspecting) = &mut self.inspecting else {
            return;
        };

        inspecting.turn = turn;
        inspecting.shown = None;

        let launcher = self.launcher.clone();
        let dir = PathBuf::from(&self.dir);
        let session = inspecting.session.clone();
        let asked = session.clone();

        let asking = cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async move {
                    let listed =
                        sessions::list(&launcher.rumbo, &dir, false, &launcher.environment)?;
                    let turns = listed
                        .iter()
                        .find(|listed| listed.session == session)
                        .map(|listed| listed.turns)
                        .unwrap_or_default();

                    if turns == 0 {
                        return Err(
                            "This session has no turn yet, so it has sent no request.".to_string()
                        );
                    }

                    let turn = turn.unwrap_or(turns).clamp(1, turns);
                    let raw = sessions::request(
                        &launcher.rumbo,
                        &dir,
                        &session,
                        turn,
                        &launcher.environment,
                    )?;
                    let raw = raw.trim().to_string();
                    let json = serde_json::from_str(&raw).map_err(|error| {
                        format!("rumbo did not print the request as expected: {error}")
                    })?;
                    let (pretty, cut) = request::pretty(&json, SHOWN);

                    Ok(Shown {
                        turn,
                        turns,
                        parts: request::parts(&json),
                        raw,
                        pretty,
                        cut,
                    })
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                let Some(inspecting) = this
                    .inspecting
                    .as_mut()
                    .filter(|inspecting| inspecting.session == asked)
                else {
                    return;
                };

                if let Ok(shown) = &read {
                    inspecting.code.update(cx, |code, cx| {
                        code.set_text(&shown.pretty, "json", cx);
                    });
                }

                inspecting.shown = Some(read);
                this.redraw_dialogs(cx);
            });
        });

        if let Some(inspecting) = &mut self.inspecting {
            inspecting._asking = Some(asking);
        }

        self.redraw_dialogs(cx);
    }

    /// The dialogs are drawn with the window, so what one shows of the
    /// workspace is drawn again when the workspace says so.
    fn redraw_dialogs(&mut self, cx: &mut Context<Self>) {
        self.dialogs.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn request_title(&self) -> String {
        match self.inspecting.as_ref().and_then(|it| it.shown.as_ref()) {
            Some(Ok(shown)) => format!("Request of turn {} of {}", shown.turn, shown.turns),
            _ => "Request".into(),
        }
    }

    fn render_request(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let muted = colors.muted_foreground;

        let Some(inspecting) = &self.inspecting else {
            return div().into_any_element();
        };

        let shown = match &inspecting.shown {
            None => {
                return h_flex()
                    .h(rems_from_px(HEIGHT))
                    .justify_center()
                    .gap_2()
                    .text_sm()
                    .text_color(muted)
                    .child(Spinner::new().xsmall())
                    .child("Asking rumbo for the request")
                    .into_any_element();
            }

            Some(Err(problem)) => {
                return div()
                    .text_sm()
                    .text_color(colors.danger)
                    .child(problem.clone())
                    .into_any_element();
            }

            Some(Ok(shown)) => shown,
        };

        // What each part holds, the longest first, with its share.
        let whole = shown.raw.len().max(1);
        let parts = shown.parts.iter().map(|part| {
            let share = part.bytes * 100 / whole;

            h_flex()
                .gap_3()
                .items_start()
                .text_size(CAPTION)
                .child(
                    div()
                        .w(rems_from_px(120.))
                        .flex_shrink_0()
                        .font_family(cx.theme().mono_family.clone())
                        .child(part.name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(muted)
                        .child(part.holds.clone()),
                )
                .child(
                    div()
                        .w(rems_from_px(110.))
                        .flex_shrink_0()
                        .text_right()
                        .text_color(muted)
                        .child(format!("{} · {share}%", request::size(part.bytes))),
                )
        });

        let about = match shown.cut {
            true => format!(
                "What the provider was sent, as rumbo rebuilds it: {} in all. Its first {} show; Copy JSON copies all of it.",
                request::size(shown.raw.len()),
                request::size(SHOWN),
            ),
            false => format!(
                "What the provider was sent, as rumbo rebuilds it: {} in all.",
                request::size(shown.raw.len()),
            ),
        };

        v_flex()
            .gap_3()
            .child(div().text_size(CAPTION).text_color(muted).child(about))
            .child(v_flex().gap_1().children(parts))
            .child(
                div()
                    .h(rems_from_px(HEIGHT))
                    .rounded_md()
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
                    .child(CodeView::new("request-json", &inspecting.code).size_full()),
            )
            .into_any_element()
    }

    /// The turn before and the one after, a copy of the request, and the
    /// way out.
    fn render_request_buttons(
        &self,
        dialogs: &Entity<ui::Dialogs>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shown = match self.inspecting.as_ref().and_then(|it| it.shown.as_ref()) {
            Some(Ok(shown)) => Some(shown),
            _ => None,
        };
        let turn = shown.map(|shown| shown.turn).unwrap_or_default();
        let turns = shown.map(|shown| shown.turns).unwrap_or_default();
        let raw = shown.map(|shown| shown.raw.clone());
        let closing = dialogs.clone();

        h_flex()
            .w_full()
            .gap_2()
            .child(
                Button::new("request-before")
                    .outline()
                    .small()
                    .icon(IconName::ChevronLeft)
                    .label("Turn Before")
                    .disabled(turn <= 1)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.ask_request(Some(turn - 1), cx)),
                    ),
            )
            .child(
                Button::new("request-after")
                    .outline()
                    .small()
                    .icon(IconName::ChevronRight)
                    .icon_end()
                    .label("Turn After")
                    .disabled(turn >= turns)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.ask_request(Some(turn + 1), cx)),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("request-copy")
                    .outline()
                    .small()
                    .icon(IconName::Copy)
                    .label("Copy JSON")
                    .disabled(raw.is_none())
                    .on_click(move |_, _, cx: &mut App| {
                        if let Some(raw) = &raw {
                            cx.write_to_clipboard(ClipboardItem::new_string(raw.clone()));
                        }
                    }),
            )
            .child(
                Button::new("request-close")
                    .primary()
                    .small()
                    .label("Close")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.inspecting = None;
                        closing.update(cx, |dialogs, cx| dialogs.close(window, cx));
                    })),
            )
            .into_any_element()
    }
}
