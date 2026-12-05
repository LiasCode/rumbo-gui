//! The composer: a card at the foot of the conversation where the person
//! writes a task, or, while a run works, something for it to read, with the
//! files given with it: images pasted into it, and files of any kind
//! chosen or dropped on it, which go by their paths; with the model the
//! session uses, which opens the picker, what the next task alone uses
//! instead, how full the model's context is and the tokens spent, and the
//! buttons that send, queue, and cancel. Over it, Working turns while a
//! run works in the session shown, the tasks queued wait, and the files a
//! mention could be show. Once the host is gone, it says why, and starts it
//! again.

use std::path::PathBuf;

use gpui::{
    AnyElement, ClipboardEntry, Context, ExternalPaths, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _,
};
use ui::input_actions::{Enter, MoveDown, MoveUp, Paste};
use ui::{
    ActiveTheme as _, Button, CAPTION, FocusNext, Icon, IconName, Sizable as _, Spinner, Textarea,
    Toast, Tooltip, h_flex, rems_from_px, v_flex,
};

use super::{CancelRun, QueueTask, Workspace, rows};
use crate::picture;

impl Workspace {
    pub(super) fn render_composer(&self, cx: &mut Context<Self>) -> AnyElement {
        let column = v_flex()
            .w_full()
            .max_w(rems_from_px(self.width))
            .mx_auto()
            .px_4()
            .pb_3()
            .pt_1()
            .gap_1();

        let muted = cx.theme().colors.muted_foreground;

        if let Some(ended) = &self.ended {
            return column
                .items_center()
                .gap_2()
                .child(
                    div()
                        .max_w_full()
                        .text_sm()
                        .text_center()
                        .text_color(muted)
                        .child(ended.clone()),
                )
                .child(
                    Button::new("start-again")
                        .track_focus(&self.start_again_focus)
                        .primary()
                        .icon(IconName::RotateCw)
                        .label("Start Again")
                        .tooltip("Start rumbo again in this session")
                        .on_click(cx.listener(|this, _, window, cx| this.start_again(window, cx))),
                )
                .into_any_element();
        }

        let working = self
            .views
            .get(&self.current)
            .is_some_and(|view| view.run.is_some());

        let send = Button::new("send")
            .primary()
            .small()
            .rounded_full()
            .icon(IconName::ArrowUp)
            .tooltip(if working {
                "Tell the run (Enter)"
            } else {
                "Send the task (Enter)"
            })
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)));

        let cancel = Button::new("cancel")
            .outline()
            .small()
            .rounded_full()
            .icon(IconName::Square)
            .tooltip("Cancel the run (Escape)")
            .on_click(cx.listener(|this, _, window, cx| this.cancel(&CancelRun, window, cx)));

        // What is written can wait for the run instead of being told to it.
        let queued = self
            .views
            .get(&self.current)
            .is_some_and(|view| !view.queue.is_empty());
        let queue = Button::new("queue")
            .outline()
            .small()
            .rounded_full()
            .icon(IconName::Clock)
            .tooltip("Queue it as the next task (Alt-Enter)")
            .on_click(cx.listener(|this, _, window, cx| this.queue(&QueueTask, window, cx)));

        let attach = Button::new("attach")
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .tooltip("Give files with it… (or drop them here)")
            .on_click(cx.listener(|this, _, window, cx| this.attach(window, cx)));

        // What the next task alone uses, with a way to take it back.
        let once = self.once.as_ref().map(|once| {
            Button::new("once")
                .secondary()
                .xsmall()
                .icon(IconName::Close)
                .icon_end()
                .label(format!("Next task: {}", once.said()))
                .tooltip("Only the next task uses it. Press to take it back")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.once = None;
                    this.focus(window, cx);
                    cx.notify();
                }))
        });

        // It stays pressed while the provider is asked what can be chosen.
        let model = Button::new("model")
            .ghost()
            .xsmall()
            .icon(IconName::Cpu)
            .label(self.model_name())
            .selected(self.picking)
            .tooltip("The model and the options of this session")
            .on_click(cx.listener(|this, _, _, cx| this.open_picker(cx)));

        // Rounded to read at a glance; its tooltip has every token.
        let usage = self.views.get(&self.current).and_then(|view| {
            let shown: Vec<String> = [view.spent.context(), view.spent.tokens()]
                .into_iter()
                .flatten()
                .collect();

            Some((shown.join(" · "), view.spent.exactly()?))
        });

        let card = v_flex()
            .w_full()
            .rounded(rems_from_px(14.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .bg(cx.theme().colors.popover)
            .shadow(cx.theme().control_shadow())
            .px_2()
            .pt_1()
            .pb_1p5()
            .gap_1()
            // Files dropped on it go with what is sent next.
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                this.take_files(dropped.paths().to_vec(), cx);
                this.focus(window, cx);
            }))
            // While a mention shows its files, the arrows move along them
            // and Enter and Tab choose one.
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.move_mention(-1, cx) || this.recall(-1, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.move_mention(1, cx) || this.recall(1, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                if this.choose_mention(None, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &FocusNext, window, cx| {
                if this.choose_mention(None, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // An image in the clipboard is pasted here; text is left for the
            // field to paste.
            .capture_action(cx.listener(|this, _: &Paste, _, cx| {
                if this.paste_images(cx) {
                    cx.stop_propagation();
                }
            }))
            .when(
                !self.pasted.is_empty() || !self.attached.is_empty(),
                |card| card.child(self.render_given(cx)),
            )
            .child(Textarea::new(&self.composer).bare(true))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(attach)
                    .child(model)
                    .children(once)
                    .when_some(usage, |row, (shown, exactly)| {
                        row.child(
                            div()
                                .id("usage")
                                .min_w_0()
                                .px_1()
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(shown)
                                .tooltip(move |_, cx| Tooltip::new(exactly.clone()).build(cx)),
                        )
                    })
                    .child(div().flex_1())
                    .when(working, |row| row.child(cancel))
                    .when(working || queued, |row| row.child(queue))
                    .child(send),
            );

        // While a run works in the session shown, it says so over the card.
        let status = working.then(|| {
            h_flex()
                .px_2()
                .gap_1p5()
                .items_center()
                .text_xs()
                .text_color(muted)
                .child(Spinner::new().xsmall())
                .child(match self.worked() {
                    Some(seconds) => format!("Working · {}", rows::clock(seconds)),
                    None => "Working".into(),
                })
        });

        column
            .children(status)
            .children(self.render_queue(cx))
            .children(self.render_mentions(cx))
            .child(card)
            .into_any_element()
    }

    /// Asks the desktop for files to give with what is sent next.
    pub(super) fn attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Give".into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;

            let _ = this.update_in(cx, |this, window, cx| {
                match chosen {
                    Ok(Ok(Some(paths))) => this.take_files(paths, cx),

                    Ok(Err(error)) => this.toast(
                        Toast::new(format!("The files could not be chosen: {error}")).danger(),
                        cx,
                    ),

                    _ => {}
                }

                this.focus(window, cx);
            });
        })
        .detach();
    }

    /// Takes files into the composer, each once: the images the window can
    /// show as images, and the rest by their paths.
    pub(super) fn take_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let paths: Vec<String> = paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .filter(|path| {
                !self.attached.contains(path)
                    && !self.pasted.iter().any(|image| image.path == *path)
            })
            .collect();
        let (images, others) = picture::given(&paths);

        self.pasted.extend(images);
        self.attached.extend(others);
        cx.notify();
    }

    /// What is given with what is sent next: the images, and the other
    /// files by their names, each with a button that takes it away.
    fn render_given(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let border = colors.border;

        let files = self.attached.iter().enumerate().map(|(index, path)| {
            let name = std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            let path = path.clone();

            h_flex()
                .id(("attached", index))
                .h(rems_from_px(24.))
                .pl_2()
                .gap_1()
                .rounded_md()
                .bg(colors.secondary)
                .text_size(CAPTION)
                .tooltip(move |_, cx| Tooltip::new(path.clone()).build(cx))
                .child(Icon::new(IconName::FileText).xsmall().color(colors.primary))
                .child(div().max_w(rems_from_px(220.)).truncate().child(name))
                .child(
                    Button::new(("unattach", index))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip("Take the file away")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if index < this.attached.len() {
                                this.attached.remove(index);
                            }

                            this.focus(window, cx);
                            cx.notify();
                        })),
                )
        });

        h_flex()
            .flex_wrap()
            .gap_2()
            .pt_1()
            .children(files)
            .children(self.pasted.iter().enumerate().map(|(index, image)| {
                h_flex()
                    .items_start()
                    .gap_0p5()
                    .child(image.shown(128., 64.).border_1().border_color(border))
                    .child(
                        Button::new(("unpaste", index))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("Take the image away")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if index < this.pasted.len() {
                                    this.pasted.remove(index);
                                }

                                // Back to the composer, so Enter sends
                                // instead of pressing the next button.
                                this.focus(window, cx);
                                cx.notify();
                            })),
                    )
            }))
            .into_any_element()
    }

    /// Takes the images in the clipboard into the composer, and says whether
    /// it held any. A model takes PNG, JPEG, GIF, and WebP; another image is
    /// refused, with a word why.
    fn paste_images(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(item) = cx.read_from_clipboard() else {
            return false;
        };

        let images: Vec<_> = item
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                ClipboardEntry::Image(image) => Some(image.clone()),
                _ => None,
            })
            .collect();

        if images.is_empty() {
            return false;
        }

        let (taken, refused): (Vec<_>, Vec<_>) = images
            .into_iter()
            .partition(|image| picture::media_type(image).is_some());

        if taken.is_empty() && !refused.is_empty() {
            let said = "The clipboard's image is not a PNG, JPEG, GIF, or WebP image";

            self.toast(Toast::new(said).danger(), cx);
        }

        // A run is given a file by its path, so the image is saved first.
        let Some(dir) = picture::pasted_dir(
            std::env::var_os("XDG_CACHE_HOME").map(Into::into),
            std::env::var_os("HOME").map(Into::into),
        ) else {
            self.toast(
                Toast::new("There is no folder to keep the pasted image in: HOME is not set")
                    .danger(),
                cx,
            );

            return true;
        };

        for image in taken {
            match picture::keep(image, &dir) {
                Ok(kept) => self.pasted.push(kept),
                Err(error) => self.toast(
                    Toast::new(format!("The pasted image was not kept: {error}")).danger(),
                    cx,
                ),
            }
        }

        cx.notify();

        true
    }
}
