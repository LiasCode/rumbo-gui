//! The bar along the top of a window that draws its own: what the view puts
//! in it, the window's buttons at its start where the desktop leaves them to
//! the window, and room that moves the window when dragged and makes it
//! fill the screen when pressed twice. Its window opens with
//! `TitleBar::window_options()`, and draws in a `WindowFrame`.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Decorations, ElementId, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, Refineable as _, Rems, RenderOnce, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TitlebarOptions, Window, WindowControlArea, WindowOptions, div, point,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::child_id;
use crate::icon::{Icon, IconName};
use crate::root::h_flex;
use crate::size::rems_from_px;
use crate::theme::ActiveTheme as _;

/// How tall the bar is.
pub const TITLE_BAR_HEIGHT: Rems = rems_from_px(34.);

/// Room at its start: on macOS, for the window's own buttons there.
#[cfg(target_os = "macos")]
const LEADING: Rems = rems_from_px(80.);
#[cfg(not(target_os = "macos"))]
const LEADING: Rems = rems_from_px(12.);

/// How wide a light is, the colors of the three, and the group their marks
/// follow the pointer by.
const LIGHT: Rems = rems_from_px(12.);
const LIGHT_CLOSE: u32 = 0xff5f57;
const LIGHT_MINIMIZE: u32 = 0xfebc2e;
const LIGHT_ZOOM: u32 = 0x28c840;
const LIGHTS: &str = "ui-window-lights";

type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct TitleBar {
    id: ElementId,
    children: Vec<AnyElement>,
    on_close_window: Option<CloseHandler>,
    inner: bool,
    style: StyleRefinement,
}

impl Default for TitleBar {
    fn default() -> Self {
        TitleBar::new()
    }
}

impl TitleBar {
    pub fn new() -> Self {
        TitleBar {
            id: "title-bar".into(),
            children: Vec::new(),
            on_close_window: None,
            inner: false,
            style: StyleRefinement::default(),
        }
    }

    /// Its id, for a window whose bar is in two parts, each over a column
    /// of its own, as one over a sidebar and one over the work.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// A part of the bar that is not at the window's start: it leaves no
    /// room for the window's buttons and draws none, since the part before
    /// it has them.
    pub fn inner(mut self) -> Self {
        self.inner = true;
        self
    }

    /// What a window with this bar opens with: its own title bar, which
    /// moves it, over what the desktop would draw.
    pub fn window_options() -> WindowOptions {
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: None,
                appears_transparent: true,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            app_owns_titlebar_drag: true,
            ..WindowOptions::default()
        }
    }

    /// What the close button does where the window draws it; without it, it
    /// closes the window.
    pub fn on_close_window(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close_window = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TitleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One of the window's buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// The window's buttons, as the three lights of a window of macOS: close,
/// always offered, then minimize and zoom when the window can. What each
/// does shows on it while the pointer is on any of them, and a window that
/// is not the one in use dims them.
#[derive(IntoElement)]
pub struct WindowLights {
    minimize: bool,
    zoom: bool,
    zoomed: bool,
    active: bool,
    on_close: Option<CloseHandler>,
}

impl WindowLights {
    /// The lights of `window`: what its desktop lets it do, and how it
    /// stands.
    pub fn of(window: &Window) -> Self {
        let can = window.window_controls();

        WindowLights {
            minimize: can.minimize,
            zoom: can.maximize,
            zoomed: window.is_maximized(),
            active: window.is_window_active(),
            on_close: None,
        }
    }

    /// All three, lit or dimmed, as a page that shows them has them.
    pub fn all(active: bool) -> Self {
        WindowLights {
            minimize: true,
            zoom: true,
            zoomed: false,
            active,
            on_close: None,
        }
    }

    /// What the close light does; without it, it closes the window.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for WindowLights {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let idle = cx.theme().colors.input;
        let active = self.active;
        let mut shown = vec![Control::Close];

        if self.minimize {
            shown.push(Control::Minimize);
        }

        if self.zoom {
            shown.push(match self.zoomed {
                true => Control::Restore,
                false => Control::Maximize,
            });
        }

        let buttons = shown.into_iter().map(|control| {
            let (id, icon, color) = match control {
                Control::Close => ("window-close", IconName::Close, LIGHT_CLOSE),
                Control::Minimize => ("window-minimize", IconName::Minus, LIGHT_MINIMIZE),
                Control::Maximize => ("window-maximize", IconName::Plus, LIGHT_ZOOM),
                Control::Restore => ("window-restore", IconName::Shrink, LIGHT_ZOOM),
            };
            let on_close = self.on_close.clone();

            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(LIGHT)
                .rounded_full()
                .bg(match active {
                    true => Hsla::from(rgb(color)),
                    false => idle,
                })
                // The press is the button's, and moves no window.
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();

                    match control {
                        Control::Minimize => window.minimize_window(),
                        Control::Maximize | Control::Restore => window.zoom_window(),
                        Control::Close => match &on_close {
                            Some(on_close) => on_close(window, cx),
                            None => window.remove_window(),
                        },
                    }
                })
                .child(
                    div()
                        .opacity(0.)
                        .group_hover(LIGHTS, |style| style.opacity(1.))
                        .child(
                            Icon::new(icon)
                                .size(LIGHT - rems_from_px(4.))
                                .color(Hsla::black().opacity(0.6)),
                        ),
                )
        });

        h_flex()
            .group(LIGHTS)
            .flex_none()
            .gap(rems_from_px(8.))
            .children(buttons)
    }
}

/// The window's buttons, where the desktop leaves them to the window: on
/// Linux, when the window draws its own frame, at the bar's start.
fn controls(on_close: Option<CloseHandler>, window: &Window) -> Option<AnyElement> {
    if !cfg!(target_os = "linux") {
        return None;
    }

    if !matches!(window.window_decorations(), Decorations::Client { .. }) {
        return None;
    }

    let lights = WindowLights {
        on_close,
        ..WindowLights::of(window)
    };

    Some(
        h_flex()
            .flex_none()
            .h_full()
            .pr(rems_from_px(12.))
            .child(lights)
            .into_any_element(),
    )
}

/// Whether a press on the bar has yet to move the window: the window moves
/// once the pointer moves while it is down.
#[derive(Default)]
struct Moving {
    pressed: bool,
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let client = matches!(window.window_decorations(), Decorations::Client { .. });
        let moving =
            window.use_keyed_state(child_id(&self.id, "moving"), cx, |_, _| Moving::default());
        let controls = match self.inner {
            true => None,
            false => controls(self.on_close_window, window),
        };

        let pressed = moving.clone();
        let released = moving.clone();
        let left = moving.clone();
        let moved = moving.clone();

        let mut bar = h_flex()
            .id(self.id.clone())
            .flex_none()
            .w_full()
            .h(TITLE_BAR_HEIGHT)
            .when(!self.inner, |bar| bar.pl(LEADING))
            .justify_between()
            .border_b_1()
            .border_color(colors.border)
            .bg(colors.background)
            // Pressed twice, it fills the screen with the window, or gives
            // it back its size.
            .on_click(|event, window, _| {
                if event.click_count() == 2 {
                    match cfg!(target_os = "macos") {
                        true => window.titlebar_double_click(),
                        false => window.zoom_window(),
                    }
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                set(&pressed, true, cx);
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                set(&released, false, cx);
            })
            .on_mouse_down_out(move |_, _, cx| {
                set(&left, false, cx);
            })
            .on_mouse_move(move |_, window, cx| {
                if moved.read(cx).pressed {
                    set(&moved, false, cx);
                    window.start_window_move();
                }
            })
            .children(controls)
            .child(
                h_flex()
                    .id(child_id(&self.id, "room"))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    // The desktop's menu of the window, where it has one.
                    .when(cfg!(target_os = "linux") && client, |room| {
                        room.on_mouse_down(MouseButton::Right, |event, window, _| {
                            window.show_window_menu(event.position)
                        })
                    })
                    .children(self.children),
            );

        bar.style().refine(&self.style);
        bar
    }
}

fn set(moving: &gpui::Entity<Moving>, pressed: bool, cx: &mut App) {
    moving.update(cx, |moving: &mut Moving, _: &mut Context<Moving>| {
        moving.pressed = pressed
    });
}
