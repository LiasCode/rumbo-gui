//! The plugins rumbo has, which bring it providers, front ends,
//! extensions, and skills. No host says them, so they are asked of rumbo's
//! command line, as the sessions there are: `rumbo plugin list` lists
//! them, `show` says what one brings, and `add`, `update`, and `rm` change
//! them. Each runs rumbo and waits for it, so it belongs on a background
//! thread.

use std::path::Path;

use crate::environment::Environment;
use crate::sessions;

/// The plugin rumbo has built in, which is always there and is neither
/// updated nor removed.
const BUILT_IN: &str = "built in";

/// A plugin as `rumbo plugin list` prints it, on a line of its own: its
/// name, where it is, and what it is for, in columns set apart by two
/// spaces or more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    /// Where it was added from: a directory, or the address of a Git
    /// repository; or that rumbo has it built in.
    pub origin: String,
    pub about: String,
}

impl Plugin {
    /// Whether rumbo has it built in, so it stays as it is.
    pub fn is_built_in(&self) -> bool {
        self.origin == BUILT_IN
    }

    /// Whether it was added from an address, which `update` brings up to
    /// date; one added from a directory is used where it is.
    pub fn updates(&self) -> bool {
        !self.is_built_in() && !Path::new(&self.origin).is_absolute()
    }
}

/// The plugins there are.
pub fn list(rumbo: &Path, dir: &Path, environment: &Environment) -> Result<Vec<Plugin>, String> {
    run(rumbo, dir, &["list"], environment).map(|printed| read(&printed))
}

/// What a plugin brings, as rumbo says it.
pub fn show(
    rumbo: &Path,
    dir: &Path,
    name: &str,
    environment: &Environment,
) -> Result<String, String> {
    run(rumbo, dir, &["show", name], environment)
}

/// Adds the plugin at `source`, a directory or the address of a Git
/// repository, agreeing to the tools of rumbo's its extensions take the
/// place of when `replaces` names them. It answers with what rumbo says
/// the plugin brings.
pub fn add(
    rumbo: &Path,
    dir: &Path,
    source: &str,
    replaces: &str,
    environment: &Environment,
) -> Result<String, String> {
    let mut arguments = vec!["add"];

    if !replaces.trim().is_empty() {
        arguments.extend(["-replaces", replaces.trim()]);
    }

    arguments.push(source.trim());

    run(rumbo, dir, &arguments, environment)
}

/// Brings a plugin added from an address up to date.
pub fn update(
    rumbo: &Path,
    dir: &Path,
    name: &str,
    environment: &Environment,
) -> Result<String, String> {
    run(rumbo, dir, &["update", name], environment)
}

/// Takes a plugin out, with what was set for what it brought.
pub fn remove(
    rumbo: &Path,
    dir: &Path,
    name: &str,
    environment: &Environment,
) -> Result<String, String> {
    run(rumbo, dir, &["rm", name], environment)
}

fn run(
    rumbo: &Path,
    dir: &Path,
    arguments: &[&str],
    environment: &Environment,
) -> Result<String, String> {
    sessions::run(rumbo, dir, "plugin", arguments, environment)
        .map(|printed| printed.trim().to_string())
}

/// Reads what `rumbo plugin list` printed. A line that has no columns is
/// a plugin by its name alone.
fn read(printed: &str) -> Vec<Plugin> {
    printed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut columns = line
                .split("  ")
                .map(str::trim)
                .filter(|part| !part.is_empty());

            Plugin {
                name: columns.next().unwrap_or_default().to_string(),
                origin: columns.next().unwrap_or_default().to_string(),
                about: columns.collect::<Vec<_>>().join("  "),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRINTED: &str = "rumbo  built in                  The providers, the terminal front end, and the MCP extension.\n\
                           notes  /home/me/plugins/notes    Keeps notes between runs.\n\
                           web    https://example.com/web   Searches the web.\n\
                           bare\n";

    #[test]
    fn reads_the_plugins_rumbo_lists_by_their_columns() {
        let plugins = read(PRINTED);

        assert_eq!(plugins.len(), 4);
        assert_eq!(plugins[0].name, "rumbo");
        assert!(plugins[0].is_built_in());
        assert!(!plugins[0].updates());
        assert_eq!(plugins[1].origin, "/home/me/plugins/notes");
        assert_eq!(plugins[1].about, "Keeps notes between runs.");
        assert!(!plugins[1].updates());
        assert!(plugins[2].updates());
        assert_eq!(plugins[3].name, "bare");
        assert!(plugins[3].origin.is_empty());
    }

    #[test]
    fn says_what_went_wrong_when_rumbo_does_not_list() {
        // `sh plugin list` fails the way rumbo would: a line on stderr.
        let error = list(Path::new("sh"), Path::new("."), &Environment::inherited()).unwrap_err();

        assert!(error.contains("plugin"), "{error}");
    }
}
