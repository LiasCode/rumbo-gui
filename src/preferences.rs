//! What the person prefers of this window, kept from one start to the next
//! in a file of its own, since rumbo keeps everything else: the theme, how
//! the window is laid out and how big it draws, and the editor projects
//! open in.
//!
//! The file is `rumbo-gui/preferences.json` under `$XDG_CONFIG_HOME`, or
//! under `~/.config` without it. It is read once at startup, and written
//! when a preference changes.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The colors of the window. Light is what the window had before it could
/// choose, so it stays the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Light or dark, as the desktop is, and changing when it does.
    System,
    #[default]
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "System",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }
}

/// The typeface the window is drawn in. Inter is the nearest to the one
/// macOS draws in, which the window looks like, so it is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    #[default]
    Inter,
    Montserrat,
    Shantell,
    /// The desktop's interface font.
    System,
}

impl Face {
    pub const ALL: [Face; 4] = [Face::Inter, Face::Montserrat, Face::Shantell, Face::System];

    pub fn label(self) -> &'static str {
        self.typeface().name()
    }

    /// The typeface of the components it names.
    pub fn typeface(self) -> ui::Typeface {
        match self {
            Face::Inter => ui::Typeface::Inter,
            Face::Montserrat => ui::Typeface::Montserrat,
            Face::Shantell => ui::Typeface::ShantellSans,
            Face::System => ui::Typeface::System,
        }
    }
}

/// How wide the conversation grows on a large window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Width {
    Narrow,
    #[default]
    Comfortable,
    Wide,
}

impl Width {
    pub const ALL: [Width; 3] = [Width::Narrow, Width::Comfortable, Width::Wide];

    pub fn label(self) -> &'static str {
        match self {
            Width::Narrow => "Narrow",
            Width::Comfortable => "Comfortable",
            Width::Wide => "Wide",
        }
    }

    /// The widest the conversation and the composer grow, in pixels.
    pub fn pixels(self) -> f32 {
        match self {
            Width::Narrow => 640.,
            Width::Comfortable => 800.,
            Width::Wide => 1080.,
        }
    }
}

/// What a press on a file of the explorer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    /// Shows it beside the tree.
    #[default]
    Viewer,
    /// Opens it in the person's editor.
    Editor,
}

impl Opens {
    pub const ALL: [Opens; 2] = [Opens::Viewer, Opens::Editor];

    pub fn label(self) -> &'static str {
        match self {
            Opens::Viewer => "Shows It Here",
            Opens::Editor => "Opens the Editor",
        }
    }
}

/// Where the files shown go, of the explorer's tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Beside {
    #[default]
    Right,
    Below,
}

impl Beside {
    pub const ALL: [Beside; 2] = [Beside::Right, Beside::Below];

    pub fn label(self) -> &'static str {
        match self {
            Beside::Right => "Right of the Tree",
            Beside::Below => "Below the Tree",
        }
    }
}

/// How far the tree sets what a folder holds in from the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Indent {
    Narrow,
    #[default]
    Regular,
    Wide,
}

impl Indent {
    pub const ALL: [Indent; 3] = [Indent::Narrow, Indent::Regular, Indent::Wide];

    pub fn label(self) -> &'static str {
        match self {
            Indent::Narrow => "Narrow",
            Indent::Regular => "Regular",
            Indent::Wide => "Wide",
        }
    }

    /// How far each level is set in, in pixels.
    pub fn pixels(self) -> f32 {
        match self {
            Indent::Narrow => 8.,
            Indent::Regular => 14.,
            Indent::Wide => 22.,
        }
    }
}

/// How the explorer of the project's files lists them, and how it shows
/// one. At first it is as it was before it could be changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Explorer {
    /// Lists the files and folders whose name starts with a dot.
    pub hidden: bool,
    /// Lists what Git ignores, such as what a build leaves.
    pub ignored: bool,
    /// Lists a folder's folders before its files.
    pub folders_first: bool,
    /// Marks each file and folder with what Git says of it.
    pub git_marks: bool,
    pub indent: Indent,
    pub opens: Opens,
    pub beside: Beside,
    /// Numbers the lines of a file shown.
    pub line_numbers: bool,
    /// Colors the words of a file shown by their syntax.
    pub syntax: bool,
}

impl Default for Explorer {
    fn default() -> Self {
        Explorer {
            hidden: true,
            ignored: true,
            folders_first: true,
            git_marks: true,
            indent: Indent::default(),
            opens: Opens::default(),
            beside: Beside::default(),
            line_numbers: true,
            syntax: true,
        }
    }
}

/// The sizes the interface is drawn at, in percent of its own, from the
/// smallest. Ctrl-+ and Ctrl-- step through them.
pub const ZOOMS: [u32; 9] = [75, 80, 90, 100, 110, 125, 150, 175, 200];

/// The interface at its own size.
pub const OWN_ZOOM: u32 = 100;

/// The next size up from `zoom` percent, or the largest.
pub fn zoom_in(zoom: u32) -> u32 {
    ZOOMS
        .into_iter()
        .find(|step| *step > zoom)
        .unwrap_or(ZOOMS[ZOOMS.len() - 1])
}

/// The next size down from `zoom` percent, or the smallest.
pub fn zoom_out(zoom: u32) -> u32 {
    ZOOMS
        .into_iter()
        .rev()
        .find(|step| *step < zoom)
        .unwrap_or(ZOOMS[0])
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
    /// The typeface everything is drawn in.
    pub typeface: Face,
    /// The sidebar is put away, for more room for the work.
    pub sidebar_hidden: bool,
    /// The sidebar's width in pixels at the interface's own size; none keeps
    /// the window's own.
    pub sidebar_width: Option<u32>,
    /// The width of the panel beside the conversation, in pixels at the
    /// interface's own size, the same for every project; none keeps the
    /// window's own.
    pub panel_width: Option<u32>,
    /// How wide the conversation grows.
    pub width: Width,
    /// The command a project's folder is opened with in an editor, such as
    /// `zed` or `code`; empty finds one of those known on the PATH.
    pub editor: String,
    /// Keeps quiet when a run ends in a session that is not shown, which the
    /// window otherwise says in a notification.
    pub quiet: bool,
    /// Has the desktop say when a run ends while the window is in the
    /// background. Off until the person turns it on, as the window said
    /// nothing to the desktop before it could.
    pub desktop_notifications: bool,
    /// How big the interface is drawn, in percent of its own size; none
    /// draws it at its own.
    pub zoom: Option<u32>,
    /// The projects pinned to the top of the sidebar, by their folder, in
    /// the order they were pinned.
    pub pinned: Vec<String>,
    /// The folders the sidebar lists as a tree: the projects inside one are
    /// under it, beside its sessions when it is a project itself.
    pub grouped: Vec<String>,
    /// How the explorer of the project's files lists and shows them.
    pub explorer: Explorer,
}

impl Preferences {
    /// How big the interface is drawn, in percent, among the sizes it is
    /// drawn at.
    pub fn zoom(&self) -> u32 {
        self.zoom
            .unwrap_or(OWN_ZOOM)
            .clamp(ZOOMS[0], ZOOMS[ZOOMS.len() - 1])
    }

    /// How many times its own size the interface is drawn.
    pub fn scale(&self) -> f32 {
        self.zoom() as f32 / OWN_ZOOM as f32
    }

    /// Pins a project to the top of the sidebar, after those pinned before
    /// it, or takes its pin away.
    pub fn set_pinned(&mut self, root: &str, pinned: bool) {
        self.pinned.retain(|kept| kept != root);

        if pinned {
            self.pinned.push(root.to_string());
        }
    }

    /// Lists the projects inside a folder under it in the sidebar, or each
    /// on its own again.
    pub fn set_grouped(&mut self, root: &str, grouped: bool) {
        self.grouped.retain(|kept| kept != root);

        if grouped {
            self.grouped.push(root.to_string());
        }
    }

    /// The preferences as they are at first, for what the settings show.
    /// What the person arranged in the window itself stays: the projects
    /// pinned, the folders grouped, and whether the sidebar is put away; and
    /// the explorer's, which has a page of its own.
    pub fn restored(&self) -> Preferences {
        Preferences {
            pinned: self.pinned.clone(),
            grouped: self.grouped.clone(),
            sidebar_hidden: self.sidebar_hidden,
            explorer: self.explorer.clone(),
            ..Preferences::default()
        }
    }

    /// Draws the interface at `zoom` percent; at its own size, nothing is
    /// kept.
    pub fn set_zoom(&mut self, zoom: u32) {
        self.zoom = (zoom != OWN_ZOOM).then_some(zoom);
    }
}

/// Where the preferences are kept, given `$XDG_CONFIG_HOME` and `$HOME`.
/// None when neither is set, and they are then kept nowhere.
pub fn path(config_home: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let base = config_home
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(".config")))?;

    Some(base.join("rumbo-gui").join("preferences.json"))
}

/// Reads the preferences. A missing file holds the defaults; one that cannot
/// be read gives the defaults too, with what is wrong with it, so the window
/// can say so instead of failing to open.
pub fn load(path: &Path) -> (Preferences, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Preferences::default(), None);
        }
        Err(error) => {
            return (
                Preferences::default(),
                Some(format!("{} could not be read: {error}", path.display())),
            );
        }
    };

    match serde_json::from_str(&text) {
        Ok(preferences) => (preferences, None),
        Err(error) => (
            Preferences::default(),
            Some(format!("{} is not usable: {error}", path.display())),
        ),
    }
}

/// Writes the preferences, making the folder they go in.
pub fn save(preferences: &Preferences, path: &Path) -> Result<(), String> {
    let written = path
        .parent()
        .map(fs::create_dir_all)
        .transpose()
        .and_then(|_| {
            let text = serde_json::to_string_pretty(preferences).map_err(std::io::Error::other)?;

            fs::write(path, text + "\n")
        });

    written.map_err(|error| format!("{} could not be written: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restoring_keeps_what_was_arranged_in_the_window() {
        let mut preferences = Preferences {
            theme: Theme::Dark,
            editor: "code".into(),
            sidebar_hidden: true,
            explorer: Explorer {
                hidden: false,
                ..Explorer::default()
            },
            ..Preferences::default()
        };

        preferences.set_zoom(150);
        preferences.set_pinned("/work/app", true);

        let restored = preferences.restored();

        assert_eq!(restored.theme, Theme::default());
        assert_eq!(restored.editor, "");
        assert_eq!(restored.zoom(), OWN_ZOOM);
        assert_eq!(restored.pinned, ["/work/app"]);
        assert_eq!(restored.explorer, preferences.explorer);
        assert!(restored.sidebar_hidden);
    }

    /// A folder of its own for one test, removed when it ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!(
                "rumbo-gui-preferences-{name}-{}",
                std::process::id()
            ));

            let _ = fs::remove_dir_all(&dir);

            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn keeps_them_in_the_configuration_folder() {
        assert_eq!(
            path(Some("/xdg".into()), Some("/home/me".into())),
            Some(PathBuf::from("/xdg/rumbo-gui/preferences.json"))
        );
        assert_eq!(
            path(Some("relative".into()), Some("/home/me".into())),
            Some(PathBuf::from("/home/me/.config/rumbo-gui/preferences.json"))
        );
        assert_eq!(path(None, None), None);
    }

    #[test]
    fn starts_light_without_a_file_and_keeps_what_is_saved() {
        let scratch = Scratch::new("saved");
        let file = scratch.0.join("rumbo-gui").join("preferences.json");

        assert_eq!(load(&file), (Preferences::default(), None));
        assert_eq!(Preferences::default().theme, Theme::Light);

        let dark = Preferences {
            theme: Theme::Dark,
            sidebar_width: Some(300),
            panel_width: Some(560),
            editor: "zed".into(),
            ..Preferences::default()
        };

        save(&dark, &file).unwrap();

        assert_eq!(load(&file), (dark, None));
        assert!(
            fs::read_to_string(&file)
                .unwrap()
                .contains(r#""theme": "dark""#)
        );
    }

    #[test]
    fn groups_a_folder_once_and_keeps_it_when_restored() {
        let mut preferences = Preferences::default();

        preferences.set_grouped("/work", true);
        preferences.set_grouped("/work", true);
        assert_eq!(preferences.grouped, ["/work"]);
        assert_eq!(preferences.restored().grouped, ["/work"]);

        preferences.set_grouped("/work", false);
        assert!(preferences.grouped.is_empty());
    }

    #[test]
    fn pins_projects_in_the_order_they_are_pinned() {
        let mut preferences = Preferences::default();

        preferences.set_pinned("/work/alpha", true);
        preferences.set_pinned("/work/beta", true);
        preferences.set_pinned("/work/alpha", true);
        assert_eq!(preferences.pinned, ["/work/beta", "/work/alpha"]);

        preferences.set_pinned("/work/beta", false);
        preferences.set_pinned("/work/gamma", false);
        assert_eq!(preferences.pinned, ["/work/alpha"]);
    }

    #[test]
    fn says_nothing_to_the_desktop_until_asked() {
        let scratch = Scratch::new("desktop");
        let file = scratch.0.join("preferences.json");

        // A file kept before the window could say anything to the desktop.
        fs::create_dir_all(&scratch.0).unwrap();
        fs::write(&file, r#"{"theme": "dark", "quiet": false}"#).unwrap();

        let (kept, problem) = load(&file);

        assert_eq!(problem, None);
        assert!(!kept.desktop_notifications);
        assert!(!Preferences::default().desktop_notifications);
    }

    #[test]
    fn draws_in_inter_until_another_typeface_is_chosen() {
        let scratch = Scratch::new("typeface");
        let file = scratch.0.join("preferences.json");

        // A file kept before the window could choose its typeface.
        fs::create_dir_all(&scratch.0).unwrap();
        fs::write(&file, r#"{"theme": "dark"}"#).unwrap();

        assert_eq!(load(&file).0.typeface, Face::Inter);

        fs::write(&file, r#"{"typeface": "montserrat"}"#).unwrap();

        let (kept, problem) = load(&file);

        assert_eq!(problem, None);
        assert_eq!(kept.typeface, Face::Montserrat);
        assert_eq!(kept.typeface.typeface(), ui::Typeface::Montserrat);
        assert_eq!(Face::Shantell.label(), "Shantell Sans");
    }

    #[test]
    fn steps_the_zoom_through_its_sizes() {
        let mut preferences = Preferences::default();

        assert_eq!(preferences.zoom(), OWN_ZOOM);
        assert_eq!(zoom_in(100), 110);
        assert_eq!(zoom_out(100), 90);

        // At either end it stays.
        assert_eq!(zoom_in(200), 200);
        assert_eq!(zoom_out(75), 75);

        // A size between two steps, as written by hand, goes to the next.
        assert_eq!(zoom_in(115), 125);
        assert_eq!(zoom_out(115), 110);

        // One beyond the sizes is drawn at the nearest.
        preferences.zoom = Some(500);
        assert_eq!(preferences.zoom(), 200);

        preferences.set_zoom(150);
        assert_eq!(preferences.zoom, Some(150));
        assert_eq!(preferences.scale(), 1.5);

        preferences.set_zoom(OWN_ZOOM);
        assert_eq!(preferences.zoom, None);
    }

    #[test]
    fn says_what_is_wrong_with_a_file_it_cannot_use() {
        let scratch = Scratch::new("wrong");
        let file = scratch.0.join("preferences.json");

        fs::create_dir_all(&scratch.0).unwrap();
        fs::write(&file, r#"{"theme": "blue"}"#).unwrap();

        let (preferences, problem) = load(&file);

        assert_eq!(preferences, Preferences::default());
        assert!(problem.unwrap().contains("not usable"));

        fs::write(&file, r#"{"later": 1}"#).unwrap();

        assert_eq!(load(&file), (Preferences::default(), None));
    }
}
