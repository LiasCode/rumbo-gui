//! The tasks that wait for a session's run (`crate::queue`): Alt-Enter in
//! the composer lines up what it holds, and each starts when the run
//! before it is done, in the session it was written for, shown or not.
//! They show over the composer, each with a way to change it or take it
//! away, and with a way to go on when a run that did not finish holds
//! them.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div};
use ui::{
    ActiveTheme as _, Button, CAPTION, Icon, IconName, Sizable as _, Toast, h_flex, rems_from_px,
    v_flex,
};

use super::{QueueTask, Workspace};
use crate::choices::Once;
use crate::conversation::Kind;
use crate::picture::{self, Picture};
use crate::protocol::RunParams;

/// A task as the composer held it when it was sent or queued.
pub(super) struct Waiting {
    pub(super) text: String,
    pub(super) images: Vec<Picture>,
    /// The files given with it that are no image the window shows.
    pub(super) others: Vec<String>,
    /// What the picker chose for this task alone.
    pub(super) once: Once,
}

impl Waiting {
    /// It in a line, as the queue shows it.
    fn said(&self) -> String {
        let files = self.images.len() + self.others.len();
        let line = self.text.lines().next().unwrap_or_default().to_string();

        match (line.is_empty(), files) {
            (_, 0) => line,
            (true, 1) => "1 file".into(),
            (true, files) => format!("{files} files"),
            (false, 1) => format!("{line} · 1 file"),
            (false, files) => format!("{line} · {files} files"),
        }
    }
}

impl Workspace {
    /// Lines up what the composer holds as the next task of the session
    /// shown. With nothing to wait for, it starts at once.
    pub(super) fn queue(&mut self, _: &QueueTask, window: &mut Window, cx: &mut Context<Self>) {
        let Some((text, images, others)) = self.composed(window, cx) else {
            return;
        };

        let task = Waiting {
            text,
            images,
            others,
            once: self.once.take().unwrap_or_default(),
        };
        let current = self.current.clone();
        let view = self.view(&current, cx);

        if view.run.is_none() && view.queue.is_empty() {
            self.begin(&current, task, cx);
        } else {
            view.queue.push(task);
        }

        cx.notify();
    }

    /// Starts a task in a session, at the host that holds it. One that
    /// cannot start, its host being gone, waits first in the queue.
    pub(super) fn begin(&mut self, session: &str, task: Waiting, cx: &mut Context<Self>) {
        let shown = session == self.current && !self.blank;
        let serial = match shown {
            true => self.here().map(|held| held.serial),
            false => self.holding(session).map(|held| held.serial),
        };

        let Some(serial) = serial else {
            self.view(session, cx).queue.put_back(task);
            self.toast(
                Toast::new("The task waits: rumbo is not running in its session").danger(),
                cx,
            );

            return;
        };

        let files: Vec<String> = picture::paths(&task.images)
            .into_iter()
            .chain(task.others.iter().cloned())
            .collect();
        let params = RunParams {
            objective: task.text.clone(),
            files,
            model: task.once.model,
            options: task.once.options,
            ..RunParams::default()
        };

        if self.start_in(
            session,
            serial,
            params,
            Kind::Task(task.text, task.images),
            cx,
        ) {
            self.name_files(session, task.others, cx);
        }
    }

    /// A run of a session ended: the task that waited for it starts, when
    /// the run is done.
    pub(super) fn follow(&mut self, session: &str, status: &str, cx: &mut Context<Self>) {
        let next = self
            .views
            .get_mut(session)
            .and_then(|view| view.queue.ended(status));

        if let Some(task) = next {
            self.begin(session, task, cx);
        }
    }

    /// Starts the task that waits first in the session shown, which a run
    /// that did not finish held.
    fn go_on(&mut self, cx: &mut Context<Self>) {
        let current = self.current.clone();
        let view = self.view(&current, cx);

        if view.run.is_some() {
            return;
        }

        if let Some(task) = view.queue.next() {
            self.begin(&current, task, cx);
        }

        cx.notify();
    }

    /// Takes a task out of the queue of the session shown; to change it,
    /// it goes back to the composer, which must hold nothing then.
    fn unqueue(&mut self, index: usize, change: bool, window: &mut Window, cx: &mut Context<Self>) {
        let empty = self.composer.read(cx).value().is_empty()
            && self.pasted.is_empty()
            && self.attached.is_empty();

        if change && !empty {
            self.toast(
                Toast::new("Send or clear what the composer holds first, to change this task"),
                cx,
            );

            return;
        }

        let current = self.current.clone();

        let Some(task) = self.view(&current, cx).queue.remove(index) else {
            return;
        };

        if change {
            self.fill(task.text, window, cx);
            self.pasted = task.images;
            self.attached = task.others;
            self.once = (!task.once.is_empty()).then_some(task.once);
        }

        self.focus(window, cx);
        cx.notify();
    }

    /// The tasks that wait in the session shown, over the composer.
    pub(super) fn render_queue(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let queue = &self.views.get(&self.current)?.queue;

        if queue.is_empty() {
            return None;
        }

        let colors = cx.theme().colors;
        let muted = colors.muted_foreground;

        let head = match queue.is_held() {
            // A run that did not finish holds them, until the person goes on.
            true => h_flex()
                .gap_2()
                .items_center()
                .child(
                    Icon::new(IconName::CircleAlert)
                        .xsmall()
                        .color(colors.warning),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child("The run did not finish, so what was queued waits"),
                )
                .child(
                    Button::new("queue-next")
                        .outline()
                        .xsmall()
                        .label("Run Next")
                        .tooltip("Start the first task that waits; the rest follow it")
                        .on_click(cx.listener(|this, _, _, cx| this.go_on(cx))),
                )
                .child(
                    Button::new("queue-clear")
                        .ghost()
                        .xsmall()
                        .label("Clear")
                        .tooltip("Take away every task that waits")
                        .on_click(cx.listener(|this, _, window, cx| {
                            let current = this.current.clone();

                            this.view(&current, cx).queue.clear();
                            this.focus(window, cx);
                            cx.notify();
                        })),
                ),

            false => h_flex().child(match queue.len() {
                1 => "Queued: starts when the run is done".to_string(),
                count => format!("{count} queued: each starts when the one before is done"),
            }),
        };

        let tasks = queue.iter().enumerate().map(|(index, task)| {
            h_flex()
                .h(rems_from_px(26.))
                .pl_2()
                .gap_1()
                .items_center()
                .rounded_md()
                .bg(colors.secondary)
                .child(Icon::new(IconName::Clock).xsmall().color(muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(colors.foreground)
                        .child(task.said()),
                )
                .child(
                    Button::new(("queue-change", index))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Pencil)
                        .tooltip("Take it back to the composer to change it")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.unqueue(index, true, window, cx)
                        })),
                )
                .child(
                    Button::new(("queue-remove", index))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip("Take it away")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.unqueue(index, false, window, cx)
                        })),
                )
        });

        Some(
            v_flex()
                .px_2()
                .gap_1()
                .text_size(CAPTION)
                .text_color(muted)
                .child(head)
                .children(tasks)
                .into_any_element(),
        )
    }
}
