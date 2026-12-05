//! The colors, corners, and type every component draws with, light or dark.
//! The palette follows macOS: its window and control grays, its blue accent
//! for what is chosen and what the keyboard is on, and its system colors
//! for what went well, what to be careful of, and what cannot be undone.

use gpui::{
    App, BoxShadow, Global, Hsla, Rems, SharedString, WindowAppearance, point, px, rgb, rgba,
};

use crate::fonts::Typeface;
use crate::size::rems_from_px;

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    /// The mode that matches how the desktop shows a window.
    pub fn of_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
        }
    }
}

/// What each part of a component is painted with. A `_foreground` is the
/// text and icons drawn on the color of the same name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeColors {
    pub background: Hsla,
    pub foreground: Hsla,
    /// Quiet surfaces, and text that matters less.
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub border: Hsla,
    /// The border of a field.
    pub input: Hsla,
    /// What marks the control the keyboard is on.
    pub ring: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_active: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub secondary_hover: Hsla,
    pub secondary_active: Hsla,
    pub secondary_foreground: Hsla,
    /// What a row or a quiet button turns to under the pointer.
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
    pub danger_active: Hsla,
    pub danger_foreground: Hsla,
    /// What went well, and what to be careful of, as an alert or a toast
    /// tells them.
    pub success: Hsla,
    pub warning: Hsla,
    /// A sidebar's ground, and what its rows turn to under the pointer or
    /// shown.
    pub sidebar: Hsla,
    pub sidebar_accent: Hsla,
    /// Surfaces that float over the rest: popovers, lists, tooltips, windows.
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    /// What covers the window behind a modal window.
    pub overlay: Hsla,
    /// Text selected in a field.
    pub selection: Hsla,
    pub caret: Hsla,
    /// The track of a switch that is off.
    pub switch: Hsla,
    /// The knob of a switch and of a slider, light on any ground.
    pub knob: Hsla,
    /// What is chosen in a segmented control, standing off its track.
    pub segment: Hsla,
    /// A scrollbar's thumb at rest, under the pointer, and dragged, and
    /// its track while the pointer is on it.
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_hover: Hsla,
    pub scrollbar_thumb_active: Hsla,
    pub scrollbar_track: Hsla,
    pub link: Hsla,
    pub link_hover: Hsla,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub colors: ThemeColors,
    /// The corners of controls.
    pub radius: Rems,
    /// The corners of surfaces that float.
    pub radius_lg: Rems,
    pub typeface: Typeface,
    /// The family code is drawn in: one the machine has, found once.
    pub mono_family: SharedString,
}

impl Global for Theme {}

/// The theme in force, as `cx.theme()`.
pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        Theme::global(self)
    }
}

impl Theme {
    pub fn light() -> Self {
        Theme {
            mode: ThemeMode::Light,
            colors: ThemeColors {
                background: hex(0xffffff),
                foreground: hex(0x1d1d1f),
                muted: hex(0xf5f5f7),
                muted_foreground: hex(0x6e6e73),
                border: hex(0xe5e5ea),
                input: hex(0xd1d1d6),
                ring: hex(BLUE_LIGHT),
                primary: hex(BLUE_LIGHT),
                primary_hover: hex(0x0071eb),
                primary_active: hex(0x0064d2),
                primary_foreground: hex(0xffffff),
                secondary: hex(0xededf0),
                secondary_hover: hex(0xe3e3e8),
                secondary_active: hex(0xd6d6db),
                secondary_foreground: hex(0x1d1d1f),
                accent: hex(0xf0f0f3),
                accent_foreground: hex(0x1d1d1f),
                danger: hex(0xff3b30),
                danger_hover: hex(0xeb362c),
                danger_active: hex(0xd43027),
                danger_foreground: hex(0xffffff),
                success: hex(0x248a3d),
                warning: hex(0xb25000),
                sidebar: hex(0xf2f2f5),
                sidebar_accent: hex(0xe0e0e5),
                popover: hex(0xfcfcfd),
                popover_foreground: hex(0x1d1d1f),
                overlay: rgba(0x00000033).into(),
                selection: rgba(0x007aff40).into(),
                caret: hex(BLUE_LIGHT),
                switch: hex(0xe9e9eb),
                knob: hex(0xffffff),
                segment: hex(0xffffff),
                scrollbar_thumb: rgba(0x00000040).into(),
                scrollbar_thumb_hover: rgba(0x00000073).into(),
                scrollbar_thumb_active: rgba(0x00000099).into(),
                scrollbar_track: rgba(0x0000000a).into(),
                link: hex(0x0066cc),
                link_hover: hex(0x0077ed),
            },
            radius: rems_from_px(6.),
            radius_lg: rems_from_px(10.),
            typeface: Typeface::default(),
            mono_family: crate::fonts::FALLBACK.into(),
        }
    }

    pub fn dark() -> Self {
        Theme {
            mode: ThemeMode::Dark,
            colors: ThemeColors {
                background: hex(0x1e1e1e),
                foreground: hex(0xe8e8ed),
                muted: hex(0x2c2c2e),
                muted_foreground: hex(0x98989d),
                border: hex(0x38383a),
                input: hex(0x48484a),
                ring: hex(BLUE_DARK),
                primary: hex(BLUE_DARK),
                primary_hover: hex(0x2a94ff),
                primary_active: hex(0x0070e0),
                primary_foreground: hex(0xffffff),
                secondary: hex(0x3a3a3c),
                secondary_hover: hex(0x444446),
                secondary_active: hex(0x505052),
                secondary_foreground: hex(0xe8e8ed),
                accent: hex(0x2e2e30),
                accent_foreground: hex(0xe8e8ed),
                danger: hex(0xff453a),
                danger_hover: hex(0xff5e54),
                danger_active: hex(0xd93b31),
                danger_foreground: hex(0xffffff),
                success: hex(0x30d158),
                warning: hex(0xff9f0a),
                sidebar: hex(0x262628),
                sidebar_accent: hex(0x3a3a3d),
                popover: hex(0x2a2a2c),
                popover_foreground: hex(0xe8e8ed),
                overlay: rgba(0x00000073).into(),
                selection: rgba(0x0a84ff66).into(),
                caret: hex(BLUE_DARK),
                switch: hex(0x39393d),
                knob: hex(0xdcdce0),
                segment: hex(0x636366),
                scrollbar_thumb: rgba(0xffffff40).into(),
                scrollbar_thumb_hover: rgba(0xffffff73).into(),
                scrollbar_thumb_active: rgba(0xffffff99).into(),
                scrollbar_track: rgba(0xffffff0a).into(),
                link: hex(0x2997ff),
                link_hover: hex(0x5eb0ff),
            },
            radius: rems_from_px(6.),
            radius_lg: rems_from_px(10.),
            typeface: Typeface::default(),
            mono_family: crate::fonts::FALLBACK.into(),
        }
    }

    pub fn of_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Theme::light(),
            ThemeMode::Dark => Theme::dark(),
        }
    }

    /// The theme in force.
    pub fn global(cx: &App) -> &Theme {
        cx.global::<Theme>()
    }

    /// The family text is drawn in.
    pub fn font_family(&self) -> SharedString {
        self.typeface.family()
    }

    /// Puts a mode in force, keeping the typefaces, and draws every window
    /// again with it.
    pub fn change(mode: ThemeMode, cx: &mut App) {
        let (typeface, mono_family) = match cx.try_global::<Theme>() {
            Some(theme) => (theme.typeface, theme.mono_family.clone()),
            None => (Typeface::default(), crate::fonts::mono(cx)),
        };

        cx.set_global(Theme {
            typeface,
            mono_family,
            ..Theme::of_mode(mode)
        });
        cx.refresh_windows();
    }

    /// Puts a typeface in force, and draws every window again with it.
    pub fn change_typeface(typeface: Typeface, cx: &mut App) {
        cx.global_mut::<Theme>().typeface = typeface;
        cx.refresh_windows();
    }

    /// The mark of the control the keyboard is on: the accent's ring
    /// around it, drawn as a shadow so it takes no room and moves nothing.
    pub fn focus_ring(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.colors.ring.opacity(0.45),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(3.),
            inset: false,
        }]
    }

    /// The shadow of a control that stands a little off its ground, as a
    /// push button or a segmented control's choice does.
    pub fn control_shadow(&self) -> Vec<BoxShadow> {
        let strength = match self.mode {
            ThemeMode::Light => 0.12,
            ThemeMode::Dark => 0.4,
        };

        vec![BoxShadow {
            color: Hsla::black().opacity(strength),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }]
    }

    /// The shadow of a small thing that is held and moved, as a slider's
    /// knob: close under it, with a hairline that keeps a light knob apart
    /// from a light ground.
    pub fn floating_shadow_small(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: Hsla::black().opacity(0.2),
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: Hsla::black().opacity(0.12),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
        ]
    }

    /// The shadow of a surface that floats over the rest: wide and soft
    /// under it, with a hairline around it that sets it off its ground.
    pub fn floating_shadow(&self) -> Vec<BoxShadow> {
        let (strength, hairline) = match self.mode {
            ThemeMode::Light => (0.18, 0.08),
            ThemeMode::Dark => (0.55, 0.5),
        };

        vec![
            BoxShadow {
                color: Hsla::black().opacity(strength),
                offset: point(px(0.), px(10.)),
                blur_radius: px(30.),
                spread_radius: px(-4.),
                inset: false,
            },
            BoxShadow {
                color: Hsla::black().opacity(hairline),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
        ]
    }
}

/// Puts the light theme in force unless one already is.
pub(crate) fn init(cx: &mut App) {
    if !cx.has_global::<Theme>() {
        let mono_family = crate::fonts::mono(cx);

        cx.set_global(Theme {
            mono_family,
            ..Theme::light()
        });
    }
}

fn hex(color: u32) -> Hsla {
    rgb(color).into()
}

// The accent of macOS, as it is on a light and on a dark ground.
const BLUE_LIGHT: u32 = 0x007aff;
const BLUE_DARK: u32 = 0x0a84ff;
