//! The editor a project's folder, or a file of it, opens in: the command
//! the person chose, or else the first of the editors this knows that is on
//! the PATH the hosts get.

use std::ffi::OsStr;
use std::path::Path;

/// Editors a person likely has, in the order they are looked for. Each
/// opens the folder or the file it is given.
const KNOWN: [&str; 7] = ["zed", "zeditor", "cursor", "code", "codium", "subl", "kate"];

/// The program and the arguments that open `target`: the command chosen,
/// split at its spaces, with the target last; or a known editor found on
/// `path`, a PATH variable. None when there is neither.
pub fn command(chosen: &str, path: Option<&OsStr>, target: &Path) -> Option<(String, Vec<String>)> {
    let mut words: Vec<String> = chosen.split_whitespace().map(str::to_string).collect();

    if words.is_empty() {
        words.push(find(path?)?);
    }

    let program = words.remove(0);

    words.push(target.display().to_string());

    Some((program, words))
}

/// The first known editor on `path`.
fn find(path: &OsStr) -> Option<String> {
    found(path).into_iter().next()
}

/// The known editors on `path`, a PATH variable, in the order they are
/// looked for: the first is the one a project opens in when none is
/// chosen, and all are what the settings offer to choose from.
pub fn found(path: &OsStr) -> Vec<String> {
    KNOWN
        .iter()
        .filter(|name| std::env::split_paths(path).any(|dir| dir.join(name).is_file()))
        .map(|name| name.to_string())
        .collect()
}

/// The commands there are to choose from: each known editor found, and
/// the command chosen when it is none of them.
pub fn choices(found: &[String], chosen: &str) -> Vec<String> {
    let chosen = chosen.trim();
    let mut choices = found.to_vec();

    if !chosen.is_empty() && !choices.iter().any(|known| known == chosen) {
        choices.push(chosen.to_string());
    }

    choices
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn opens_with_the_command_chosen_and_its_arguments() {
        assert_eq!(
            command("code --new-window", None, Path::new("/work/app")),
            Some((
                "code".into(),
                vec!["--new-window".into(), "/work/app".into()]
            ))
        );
    }

    #[test]
    fn offers_the_editors_found_and_the_command_chosen() {
        let found = vec!["zed".to_string(), "code".to_string()];

        assert_eq!(choices(&found, ""), ["zed", "code"]);
        assert_eq!(choices(&found, " code "), ["zed", "code"]);
        assert_eq!(
            choices(&found, "code --new-window"),
            ["zed", "code", "code --new-window"]
        );
        assert_eq!(choices(&[], "nvim-qt"), ["nvim-qt"]);
    }

    #[test]
    fn finds_a_known_editor_on_the_path_when_none_is_chosen() {
        let dir = std::env::temp_dir().join(format!("rumbo-gui-editor-{}", std::process::id()));

        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("code"), "").unwrap();

        let path = std::env::join_paths([Path::new("/no/such/dir"), &dir]).unwrap();

        assert_eq!(
            command(" ", Some(&path), Path::new("/work/app")),
            Some(("code".into(), vec!["/work/app".into()]))
        );
        assert_eq!(command("", None, Path::new("/work/app")), None);
        assert_eq!(found(&path), ["code"]);

        fs::remove_dir_all(&dir).unwrap();
    }
}
