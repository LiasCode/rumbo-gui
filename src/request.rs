//! The request a turn sent the provider, as `rumbo request` prints it: the
//! parameters of its `complete`, as JSON. The window shows it as it is,
//! and over it what each of its parts holds and how much of the request
//! it takes, read by its shape alone, so a person sees at a glance what
//! the model was given and what fills its context.

use serde_json::Value as Json;

/// How many of the names of a list's items are said.
const NAMED: usize = 12;

/// The longest text said whole.
const SAID: usize = 60;

/// One field of the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    /// What it holds, in a few words.
    pub holds: String,
    /// How long it is as JSON, in bytes.
    pub bytes: usize,
}

/// The fields of a request, the longest first.
pub fn parts(request: &Json) -> Vec<Part> {
    let Json::Object(fields) = request else {
        return Vec::new();
    };

    let mut parts: Vec<Part> = fields
        .iter()
        .map(|(name, value)| Part {
            name: name.clone(),
            holds: holds(value),
            bytes: value.to_string().len(),
        })
        .collect();

    parts.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.cmp(&b.name)));
    parts
}

/// What a value holds: itself when it is short, else how much of what.
/// The items of a list that name themselves are said by name.
fn holds(value: &Json) -> String {
    match value {
        Json::Null => "none".into(),
        Json::Bool(_) | Json::Number(_) => value.to_string(),

        Json::String(text) if text.chars().count() <= SAID => text.clone(),
        Json::String(text) => format!("{} characters of text", text.chars().count()),

        Json::Array(items) => {
            let names: Vec<&str> = items
                .iter()
                .filter_map(|item| item.get("name").and_then(Json::as_str))
                .collect();
            let count = counted(items.len(), "item");

            if names.is_empty() || names.len() != items.len() {
                return count;
            }

            let more = match names.len() > NAMED {
                true => ", …",
                false => "",
            };
            let said: Vec<&str> = names.into_iter().take(NAMED).collect();

            format!("{count}: {}{more}", said.join(", "))
        }

        Json::Object(fields) => {
            let names: Vec<&str> = fields.keys().map(String::as_str).take(NAMED).collect();

            format!("{}: {}", counted(fields.len(), "field"), names.join(", "))
        }
    }
}

fn counted(count: usize, what: &str) -> String {
    match count {
        1 => format!("1 {what}"),
        count => format!("{count} {what}s"),
    }
}

/// A size in bytes, as a person reads it.
pub fn size(bytes: usize) -> String {
    const KB: f64 = 1024.;

    let bytes = bytes as f64;

    if bytes < KB {
        format!("{bytes} B")
    } else if bytes < KB * KB {
        format!("{:.1} KB", bytes / KB)
    } else {
        format!("{:.1} MB", bytes / KB / KB)
    }
}

/// The request set out over lines, to read it; and whether it was cut at
/// `limit` bytes, at the end of a line, being longer than what is shown.
pub fn pretty(request: &Json, limit: usize) -> (String, bool) {
    let text = serde_json::to_string_pretty(request).unwrap_or_else(|_| request.to_string());

    if text.len() <= limit {
        return (text, false);
    }

    let mut end = limit;

    while !text.is_char_boundary(end) {
        end -= 1;
    }

    let cut = match text[..end].rfind('\n') {
        Some(line) => &text[..line],
        None => &text[..end],
    };

    (cut.to_string(), true)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn says_what_each_part_holds_the_longest_first() {
        let request = json!({
            "model": "big",
            "max_tokens": 4096,
            "tools": [{"name": "bash", "description": "Run a command"}, {"name": "read"}],
            "messages": [{"role": "user", "content": "x".repeat(200)}],
            "options": {"effort": "high"},
        });

        let parts = parts(&request);
        let said: Vec<(&str, &str)> = parts
            .iter()
            .map(|part| (part.name.as_str(), part.holds.as_str()))
            .collect();

        assert_eq!(
            said,
            [
                ("messages", "1 item"),
                ("tools", "2 items: bash, read"),
                ("options", "1 field: effort"),
                ("model", "big"),
                ("max_tokens", "4096"),
            ]
        );
        assert!(parts[0].bytes > 200);
    }

    #[test]
    fn a_long_text_is_counted_and_what_is_no_object_has_no_parts() {
        let request = json!({"system": "s".repeat(500)});

        assert_eq!(parts(&request)[0].holds, "500 characters of text");
        assert!(parts(&json!([1, 2])).is_empty());
    }

    #[test]
    fn says_sizes_as_a_person_reads_them() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1536), "1.5 KB");
        assert_eq!(size(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn cuts_a_long_request_at_the_end_of_a_line() {
        let request = json!({"a": "é".repeat(40), "b": 1});
        let (whole, cut) = pretty(&request, 10_000);

        assert!(!cut);
        assert!(whole.contains("\"b\": 1"));

        let (shown, cut) = pretty(&request, 60);

        assert!(cut);
        assert!(shown.len() <= 60);
        assert!(whole.starts_with(&shown));
    }
}
