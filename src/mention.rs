//! A file of the project named in the composer with `@`: what is being
//! typed after it, the files it could be, and the text once one is chosen.
//! The file chosen is given with the task by its path, as one attached is,
//! and its path stays in the text, so the task says which file is meant.

use std::ops::Range;
use std::path::Path;

/// The most files a folder outside Git is walked for.
const WALKED: usize = 20_000;

/// Folders a walk does not go into: what is hidden, and what holds built
/// or fetched files in most projects.
const SKIPPED: [&str; 4] = ["target", "node_modules", "dist", "build"];

/// What is being typed after an `@`, up to the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Where it is in the text, the `@` included.
    pub range: Range<usize>,
    pub query: String,
}

/// The mention the cursor is at the end of: an `@` that starts the text or
/// follows a space, and what follows it without a space, up to the cursor.
pub fn at(text: &str, cursor: usize) -> Option<Mention> {
    let before = text.get(..cursor)?;
    let start = before.rfind('@')?;
    let query = &before[start + 1..];

    let begins = before[..start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);

    if !begins || query.chars().any(char::is_whitespace) {
        return None;
    }

    Some(Mention {
        range: start..cursor,
        query: query.to_string(),
    })
}

/// The files a mention could be, the likeliest first: those whose name
/// starts with what was typed, then those whose name holds it, then those
/// whose path does; among equals, the shortest path. Letters match
/// whatever their case.
pub fn matches<'a>(files: &'a [String], query: &str, limit: usize) -> Vec<&'a str> {
    let query = query.to_lowercase();

    let mut found: Vec<(u8, usize, &str)> = files
        .iter()
        .filter_map(|file| {
            let path = file.to_lowercase();
            let name = path.rsplit('/').next().unwrap_or(&path);

            let rank = if name.starts_with(&query) {
                0
            } else if name.contains(&query) {
                1
            } else if path.contains(&query) {
                2
            } else {
                return None;
            };

            Some((rank, file.len(), file.as_str()))
        })
        .collect();

    found.sort();
    found.truncate(limit);

    found.into_iter().map(|(_, _, file)| file).collect()
}

/// The text with a mention replaced by the path chosen and a space, and
/// where the cursor is after it.
pub fn replace(text: &str, mention: &Mention, path: &str) -> (String, usize) {
    let mut replaced = String::with_capacity(text.len() + path.len() + 1);

    replaced.push_str(&text[..mention.range.start]);
    replaced.push_str(path);
    replaced.push(' ');

    let cursor = replaced.len();

    replaced.push_str(text[mention.range.end..].trim_start_matches(' '));

    (replaced, cursor)
}

/// The files under a folder that is in no Git repository, by their paths
/// from it, in the order of their names. It reads the folders, so it
/// belongs on a background thread.
pub fn walk(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];

    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();

            if name.starts_with('.') {
                continue;
            }

            if path.is_dir() {
                if !SKIPPED.contains(&name.as_str()) {
                    folders.push(path);
                }

                continue;
            }

            if let Ok(inside) = path.strip_prefix(dir) {
                files.push(inside.to_string_lossy().into_owned());
            }

            if files.len() >= WALKED {
                files.sort();

                return files;
            }
        }
    }

    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn finds_what_is_typed_after_an_at_sign() {
        assert_eq!(
            at("fix @src/ma", 11),
            Some(Mention {
                range: 4..11,
                query: "src/ma".into()
            })
        );
        assert_eq!(at("@", 1).map(|mention| mention.query), Some(String::new()));

        // The cursor is what it reaches to.
        assert_eq!(
            at("fix @main here", 7).map(|mention| mention.query),
            Some("ma".into())
        );
    }

    #[test]
    fn an_at_sign_inside_a_word_or_left_behind_is_no_mention() {
        assert_eq!(at("mail me@example.com", 19), None);
        assert_eq!(at("see @main and", 13), None);
        assert_eq!(at("no sign", 7), None);
    }

    #[test]
    fn ranks_names_before_paths_and_short_before_long() {
        let files: Vec<String> = [
            "docs/main-ideas.md",
            "src/main.rs",
            "src/domain.rs",
            "main/readme.md",
            "src/shell/Main.rs",
        ]
        .map(String::from)
        .to_vec();

        assert_eq!(
            matches(&files, "main", 10),
            [
                "src/main.rs",
                "src/shell/Main.rs",
                "docs/main-ideas.md",
                "src/domain.rs",
                "main/readme.md",
            ]
        );
        assert_eq!(matches(&files, "MAIN", 2).len(), 2);
        assert!(matches(&files, "nothing", 10).is_empty());
    }

    #[test]
    fn puts_the_path_chosen_where_the_mention_was() {
        let text = "fix @ma and test";
        let mention = at(text, 7).unwrap();

        assert_eq!(
            replace(text, &mention, "src/main.rs"),
            ("fix src/main.rs and test".to_string(), 16)
        );
    }

    #[test]
    fn walks_a_folder_without_what_is_hidden_or_built() {
        let dir = std::env::temp_dir().join(format!("rumbo-gui-mention-{}", std::process::id()));

        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("target")).unwrap();
        fs::write(dir.join("src/main.rs"), "").unwrap();
        fs::write(dir.join("readme.md"), "").unwrap();
        fs::write(dir.join(".git/config"), "").unwrap();
        fs::write(dir.join("target/out"), "").unwrap();

        assert_eq!(walk(&dir), ["readme.md", "src/main.rs"]);

        fs::remove_dir_all(&dir).unwrap();
    }
}
