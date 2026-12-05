//! The settings a function of the host lists, made of the changes it says
//! its `-set` function takes. `system-values`, `provider-values`, and
//! `extension-values` each answer with changes as `name=value`, as rumbo's
//! terminal UI completes them; the changes of one name are one setting,
//! which the settings show on a row: what it is for, what is in force, and
//! every value it takes, so none is left for the person to guess.
//!
//! A change whose value is empty gives the setting back to its default. A
//! name that comes with that change alone takes what is typed. rumbo marks
//! the value in force at the start of its description, as `in force` or
//! `in force: value`, and what follows a `;` is what the value is for; a
//! host that marks another way leaves a setting without a value in force,
//! and with all its values still to choose from.

use crate::protocol::Value;

/// The mark rumbo puts at the start of the description of a value in
/// force, alone or before the value itself.
const IN_FORCE: &str = "in force";

/// One value a setting takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    /// The name a person knows it by, when it has one.
    pub label: String,
    /// What tells it apart, as the host says it.
    pub about: String,
}

impl Choice {
    /// What a person reads for it: its label, else the value.
    pub fn name(&self) -> &str {
        match self.label.is_empty() {
            true => &self.value,
            false => &self.label,
        }
    }
}

/// One setting: a name, with the values it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub name: String,
    /// What it is for, as the host says it: what its values share, or what
    /// the host says of the one typed.
    pub about: String,
    /// The values it takes; none for one that takes what is typed.
    pub choices: Vec<Choice>,
    /// The value in force, when the host marks one; none is its default.
    pub current: Option<String>,
    /// What the host says of giving it back to its default, when it lists
    /// that among its values: what the default is.
    pub back: String,
    /// Whether a value was chosen for it, which rumbo says by listing the
    /// change that gives it back, as it does only then.
    pub set: bool,
}

impl Setting {
    /// Whether a value was chosen that its list does not hold, such as a
    /// model typed: something is set, and no value listed is marked.
    pub fn is_unlisted(&self) -> bool {
        self.set && !self.is_typed() && self.current.is_none()
    }

    /// Whether it takes only what is typed, having no list of values.
    pub fn is_typed(&self) -> bool {
        self.choices.is_empty()
    }

    /// The choice in force, when the value in force is one of them.
    pub fn chosen(&self) -> Option<&Choice> {
        let current = self.current.as_ref()?;

        self.choices.iter().find(|choice| choice.value == *current)
    }

    /// Its name as a title: its words apart, the first with a capital.
    pub fn title(&self) -> String {
        let words = self.name.replace(['_', '-'], " ");
        let mut letters = words.chars();

        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => words,
        }
    }

    /// The change that sets it to `value`, as its `-set` function takes it;
    /// an empty value gives it back to its default.
    pub fn change(&self, value: &str) -> String {
        format!("{}={}", self.name, value.trim())
    }
}

/// The settings the changes are of, in the order their names first come.
/// What is no change, having no `=`, is left out.
pub fn settings(values: &[Value]) -> Vec<Setting> {
    let mut settings: Vec<Setting> = Vec::new();

    for listed in values {
        let Some((name, value)) = listed.value.split_once('=') else {
            continue;
        };

        let (marked, about) = marked(&listed.description);
        let index = match settings.iter().position(|setting| setting.name == name) {
            Some(index) => index,
            None => {
                settings.push(Setting {
                    name: name.to_string(),
                    about: String::new(),
                    choices: Vec::new(),
                    current: None,
                    back: String::new(),
                    set: false,
                });

                settings.len() - 1
            }
        };
        let setting = &mut settings[index];

        // The empty value gives the setting back: it is no value of its
        // own, but what the host says with it is about the setting.
        if value.is_empty() {
            if let Some(Mark::Value(current)) = marked {
                setting.current = Some(current);
            }

            setting.back = about;
            setting.set = true;

            continue;
        }

        if marked.is_some() {
            setting.current = Some(value.to_string());
        }

        setting.choices.push(Choice {
            value: value.to_string(),
            label: listed.label.clone(),
            about,
        });
    }

    for setting in &mut settings {
        share(setting);
    }

    settings
}

/// What every value of a setting says alike is about the setting, and is
/// said once, for it, instead of beside each value. What the host says of
/// a setting that takes what is typed came with its empty value.
fn share(setting: &mut Setting) {
    let Some(first) = setting.choices.first().map(|choice| choice.about.clone()) else {
        setting.about = std::mem::take(&mut setting.back);
        setting.set = setting.current.is_some();
        return;
    };

    if first.is_empty() || setting.choices.iter().any(|choice| choice.about != first) {
        return;
    }

    setting.about = first;

    for choice in &mut setting.choices {
        choice.about.clear();
    }
}

/// How the host marks a value in force.
#[derive(Debug, PartialEq, Eq)]
enum Mark {
    /// The value listed is the one in force.
    This,
    /// The value in force, of a setting that takes what is typed.
    Value(String),
}

/// The mark at the start of a description, and what the description says
/// after it.
fn marked(description: &str) -> (Option<Mark>, String) {
    let (first, rest) = match description.split_once("; ") {
        Some((first, rest)) => (first, rest),
        None => (description, ""),
    };

    if first == IN_FORCE {
        return (Some(Mark::This), rest.to_string());
    }

    match first
        .strip_prefix(IN_FORCE)
        .and_then(|after| after.strip_prefix(": "))
    {
        Some(value) => (Some(Mark::Value(value.to_string())), rest.to_string()),
        None => (None, description.to_string()),
    }
}

/// The programs `rumbo` and its plugins bring that start as something
/// else than their own name, as the commands a new program can start
/// with: each command once, with the program that starts so.
pub fn commands(programs: &[Value]) -> Vec<(String, String)> {
    let mut commands: Vec<(String, String)> = Vec::new();

    for program in programs {
        let command = program.description.trim();

        if command.is_empty() || commands.iter().any(|(known, _)| known == command) {
            continue;
        }

        commands.push((command.to_string(), program.value.clone()));
    }

    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(value: &str, label: &str, description: &str) -> Value {
        Value {
            value: value.into(),
            label: label.into(),
            description: description.into(),
        }
    }

    #[test]
    fn makes_one_setting_of_the_changes_of_one_name() {
        let listed = [
            value(
                "default_provider=anthropic",
                "",
                "provider a new session starts with",
            ),
            value(
                "default_provider=toy",
                "",
                "provider a new session starts with",
            ),
            value(
                "max_turns=",
                "",
                "model responses after which a run is stopped",
            ),
            value("computer=on", "", "on gives the model the computer tool"),
            value("computer=off", "", "on gives the model the computer tool"),
            value("no change", "", ""),
        ];
        let settings = settings(&listed);
        let names: Vec<&str> = settings.iter().map(|each| each.name.as_str()).collect();

        assert_eq!(names, ["default_provider", "max_turns", "computer"]);
        assert_eq!(settings[0].about, "provider a new session starts with");
        assert_eq!(settings[0].choices.len(), 2);
        assert_eq!(settings[0].choices[1].value, "toy");
        assert!(settings[0].choices[1].about.is_empty());
        assert_eq!(settings[0].current, None);
        assert!(settings[1].is_typed());
        assert_eq!(
            settings[1].about,
            "model responses after which a run is stopped"
        );
        assert_eq!(settings[0].title(), "Default provider");
        assert_eq!(settings[1].change(" 90 "), "max_turns=90");
        assert_eq!(settings[1].change(""), "max_turns=");
    }

    #[test]
    fn takes_the_value_in_force_from_the_mark_rumbo_puts() {
        let listed = [
            value(
                "default_provider=",
                "",
                "empty: gives it back to -p chooses one",
            ),
            value(
                "default_provider=anthropic",
                "",
                "provider a new session starts with",
            ),
            value(
                "default_provider=toy",
                "",
                "in force; provider a new session starts with",
            ),
            value(
                "max_turns=",
                "",
                "in force: 90; empty: gives it back to 150; model responses after which a run is stopped",
            ),
            value("effort=low", "", ""),
            value("effort=high", "", "in force"),
        ];
        let settings = settings(&listed);

        assert_eq!(settings[0].current.as_deref(), Some("toy"));
        assert_eq!(settings[0].chosen().map(Choice::name), Some("toy"));
        assert_eq!(settings[0].about, "provider a new session starts with");
        assert_eq!(settings[0].back, "empty: gives it back to -p chooses one");
        assert_eq!(settings[1].current.as_deref(), Some("90"));
        assert!(settings[1].back.is_empty());
        assert_eq!(
            settings[1].about,
            "empty: gives it back to 150; model responses after which a run is stopped"
        );
        assert_eq!(settings[2].current.as_deref(), Some("high"));
        assert!(settings[2].about.is_empty());
    }

    #[test]
    fn keeps_what_tells_each_value_apart_beside_it() {
        let listed = [
            value("model=small", "Small", "fast"),
            value("model=big", "Big", "in force; thorough"),
        ];
        let settings = settings(&listed);

        assert!(settings[0].about.is_empty());
        assert_eq!(settings[0].choices[0].name(), "Small");
        assert_eq!(settings[0].choices[1].about, "thorough");
        assert_eq!(settings[0].chosen().map(Choice::name), Some("Big"));
    }

    #[test]
    fn a_host_that_marks_another_way_leaves_every_value_to_choose_from() {
        let listed = [
            value("effort=low", "", "used now"),
            value("effort=high", "", "in forceful words"),
        ];
        let settings = settings(&listed);

        assert_eq!(settings[0].current, None);
        assert_eq!(settings[0].choices.len(), 2);
        assert_eq!(settings[0].choices[1].about, "in forceful words");
    }

    #[test]
    fn offers_each_command_a_program_starts_with_once() {
        let programs = [
            value("anthropic", "", "{self} provide anthropic"),
            value("toy", "", "python3 /srv/provider.py"),
            value("toy2", "", "python3 /srv/provider.py"),
            value("bare", "", ""),
        ];

        assert_eq!(
            commands(&programs),
            [
                (
                    "{self} provide anthropic".to_string(),
                    "anthropic".to_string()
                ),
                ("python3 /srv/provider.py".to_string(), "toy".to_string()),
            ]
        );
    }
}
