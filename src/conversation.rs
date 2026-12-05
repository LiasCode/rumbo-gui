//! What the window shows of a session: the tasks the person gave, what the
//! model answered, the tools it called, and what the host and the provider
//! said; and, after all of it, what the person told a run that the run has
//! not read yet. It is built from the protocol's events and the window's
//! requests alone, so the view only draws it.

use serde_json::Value as Json;

use crate::picture::{self, Picture};
use crate::protocol::{self, Event};

/// Identifies an item for as long as the conversation lives, whatever its
/// position.
pub type ItemId = u64;

/// Whose a function, an answer, or a diagnostic is, which says who can fix
/// what it reports: the host, the session's provider, or an extension, by
/// its name, which is empty for a line of an extension's own output, since
/// that line starts with the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Host,
    Provider,
    Extension(String),
}

/// One line of what a call changes in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Removed(String),
    Added(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    /// The call by the argument that identifies it, such as the command.
    pub summary: String,
    /// The arguments as the model gave them, laid out for reading.
    pub args: String,
    /// What the call changes in a file, when its arguments say: the text it
    /// replaces and the text it puts instead, or what it writes.
    pub change: Vec<Line>,
    /// What the call says it is doing while it works, when its tool says.
    pub progress: String,
    /// What the model received, once the call finished.
    pub result: Option<String>,
    /// The call failed, or never finished because its run ended first.
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// An objective the person gave, which starts a run, and the images
    /// given with it.
    Task(String, Vec<Picture>),
    /// What the person told a run while it worked, and the images given
    /// with it. It waits after the items until the run reads it.
    Steer(String, Vec<Picture>),
    /// The model's visible answer, which grows while it streams.
    Reply(String),
    Tool(Tool),
    /// The names of the ambient context sections sent to the model.
    Context(Vec<String>),
    /// The paths of files given with the message before it that are no
    /// image the window shows, such as a PDF given from the terminal UI.
    Files(Vec<String>),
    Log {
        source: Source,
        text: String,
    },
    /// A run that did not finish its task, and why.
    Stopped {
        cancelled: bool,
        reason: String,
    },
    /// A run this window followed that finished its task: how long it took
    /// and how many tools it called.
    Finished {
        seconds: u64,
        tools: usize,
    },
    /// What a command answered, or why it failed.
    Answer {
        source: Source,
        command: String,
        text: String,
        failed: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub kind: Kind,
}

/// What an event did to the conversation's rows, so a view can update only
/// that. The rows are the items, then what still waits for a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Nothing,
    /// A new row at this index; those after it move down one.
    Inserted(usize),
    /// The row at this index changed.
    Updated(usize),
    /// The row at this index is gone; those after it move up one.
    Removed(usize),
    /// The row at `from` is now at `to`, as when a run reads one message
    /// of several waiting for it.
    Moved {
        from: usize,
        to: usize,
    },
}

/// A visible row: one item, or a group of consecutive tool calls.
#[derive(Debug, Clone, Copy)]
pub struct RowGroup {
    pub first: ItemId,
    pub start: usize,
    pub len: usize,
}

impl RowGroup {
    pub fn same_items(&self, other: &Self) -> bool {
        self.first == other.first && self.len == other.len
    }
}

/// A shortcut to one of the person's messages in the visible list.
#[derive(Debug, PartialEq, Eq)]
pub struct MessageMark {
    pub id: ItemId,
    pub row: usize,
    pub preview: String,
}

#[derive(Debug, Default)]
pub struct Conversation {
    items: Vec<Item>,
    /// What the person told a run that the run has not read yet, in the
    /// order told. Each shows after the items until the run reads it.
    waiting: Vec<Item>,
    next_id: ItemId,
}

impl Conversation {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// How many rows it shows: the items, then what still waits for a run.
    pub fn rows(&self) -> usize {
        self.items.len() + self.waiting.len()
    }

    /// The row at `index`, and whether it still waits for its run to read
    /// it.
    pub fn row(&self, index: usize) -> Option<(&Item, bool)> {
        match self.items.get(index) {
            Some(item) => Some((item, false)),
            None => self
                .waiting
                .get(index - self.items.len())
                .map(|item| (item, true)),
        }
    }

    /// Groups calls without changing the transcript used by history and export.
    pub fn groups(&self) -> Vec<RowGroup> {
        let mut groups: Vec<RowGroup> = Vec::new();
        let mut previous_tool = false;

        for (index, item) in self.items.iter().chain(&self.waiting).enumerate() {
            let tool = matches!(item.kind, Kind::Tool(_));

            if tool && previous_tool {
                groups.last_mut().expect("the preceding tool has a row").len += 1;
            } else {
                groups.push(RowGroup {
                    first: item.id,
                    start: index,
                    len: 1,
                });
            }

            previous_tool = tool;
        }

        groups
    }

    /// The person's messages and their positions in the visible conversation.
    pub fn message_marks(&self, groups: &[RowGroup]) -> Vec<MessageMark> {
        groups
            .iter()
            .enumerate()
            .filter_map(|(row, group)| {
                let (item, _) = self.row(group.start)?;
                let text = match &item.kind {
                    Kind::Task(text, _) | Kind::Steer(text, _) => text,
                    _ => return None,
                };
                let preview = first_line(text);

                Some(MessageMark {
                    id: item.id,
                    row,
                    preview: if preview.is_empty() {
                        "Image message".into()
                    } else {
                        preview
                    },
                })
            })
            .collect()
    }

    pub fn push(&mut self, kind: Kind) -> Change {
        self.next_id += 1;
        self.items.push(Item {
            id: self.next_id,
            kind,
        });

        Change::Inserted(self.items.len() - 1)
    }

    /// Names, after a message, the files given with it that are no image,
    /// and gives back the message's change.
    fn name_files(&mut self, others: Vec<String>, change: Change) -> Change {
        if !others.is_empty() {
            self.push(Kind::Files(others));
        }

        change
    }

    /// Shows what the person told a run at once, after everything else,
    /// until the run reads it.
    pub fn wait(&mut self, text: String, images: Vec<Picture>) -> (ItemId, Change) {
        self.next_id += 1;
        self.waiting.push(Item {
            id: self.next_id,
            kind: Kind::Steer(text, images),
        });

        (self.next_id, Change::Inserted(self.rows() - 1))
    }

    /// The run read what the person told it: it joins the items where the
    /// run read it, before what still waits.
    pub fn heard(&mut self, id: ItemId) -> Change {
        let Some(position) = self.waiting.iter().position(|item| item.id == id) else {
            return Change::Nothing;
        };

        let from = self.items.len() + position;
        let item = self.waiting.remove(position);

        self.items.push(item);

        match self.items.len() - 1 {
            to if to == from => Change::Updated(to),
            to => Change::Moved { from, to },
        }
    }

    /// The run will never read what the person told it: it is taken away,
    /// and given back.
    pub fn withdraw(&mut self, id: ItemId) -> Option<(String, Vec<Picture>, Change)> {
        let position = self.waiting.iter().position(|item| item.id == id)?;
        let row = self.items.len() + position;

        match self.waiting.remove(position).kind {
            Kind::Steer(text, images) => Some((text, images, Change::Removed(row))),
            _ => None,
        }
    }

    /// Adds what one event of a run says. Events it does not show, such as
    /// a turn's usage, change nothing.
    pub fn apply(&mut self, event: &Event) -> Change {
        match event.kind.as_str() {
            protocol::EVENT_TEXT => self.reply(&event.text),

            protocol::EVENT_TOOL_STARTED => self.push(Kind::Tool(Tool {
                name: event.name.clone(),
                summary: summary(&event.name, event.args.as_ref()),
                args: layout(event.args.as_ref()),
                change: change(event.args.as_ref()),
                progress: String::new(),
                result: None,
                failed: false,
            })),

            protocol::EVENT_TOOL_PROGRESS => match self.open_call(&event.name) {
                Some((index, tool)) => {
                    tool.progress = event.text.clone();
                    Change::Updated(index)
                }

                None => Change::Nothing,
            },

            protocol::EVENT_TOOL_FINISHED => self.finish(event),

            // A new objective starts a new run, so the one before is over.
            // Both come only in a history, which shows no change one by one.
            protocol::EVENT_OBJECTIVE => {
                self.settle();

                let (pictures, others) = picture::given(&event.files);
                let change = self.push(Kind::Task(event.text.clone(), pictures));

                self.name_files(others, change)
            }

            protocol::EVENT_STEER => {
                let (pictures, others) = picture::given(&event.files);
                let change = self.push(Kind::Steer(event.text.clone(), pictures));

                self.name_files(others, change)
            }

            // A history says how long a run took, when its session knows.
            protocol::EVENT_ENDED => {
                let seconds = (event.took > 0).then_some(event.took as u64 / 1000);

                self.end_after(&event.status, &event.text, seconds)
            }

            protocol::EVENT_CONTEXT => self.push(Kind::Context(event.sections.clone())),

            protocol::EVENT_LOG => {
                let source = match event.source.as_str() {
                    protocol::SOURCE_PROVIDER => Source::Provider,
                    protocol::SOURCE_EXTENSION => Source::Extension(String::new()),
                    _ => Source::Host,
                };

                self.push(Kind::Log {
                    source,
                    text: event.text.clone(),
                })
            }

            _ => Change::Nothing,
        }
    }

    /// Records how a run ended, when it did not finish its task.
    pub fn end(&mut self, status: &str, error: &str) -> Change {
        self.end_after(status, error, None)
    }

    /// Records how a run ended, and, for one that finished and was followed
    /// for `seconds`, how long it took and the tools it called since its
    /// task.
    pub fn end_after(&mut self, status: &str, error: &str, seconds: Option<u64>) -> Change {
        self.settle();

        match status {
            protocol::RUN_DONE => match seconds {
                Some(seconds) => {
                    let tools = self
                        .items
                        .iter()
                        .rev()
                        .take_while(|item| !matches!(item.kind, Kind::Task(..)))
                        .filter(|item| matches!(item.kind, Kind::Tool(_)))
                        .count();

                    self.push(Kind::Finished { seconds, tools })
                }

                None => Change::Nothing,
            },
            protocol::RUN_CANCELLED => self.push(Kind::Stopped {
                cancelled: true,
                reason: String::new(),
            }),
            _ => self.push(Kind::Stopped {
                cancelled: false,
                reason: error.to_string(),
            }),
        }
    }

    /// Marks the tool calls still open as failed: their run is over, so they
    /// never finish. Their rows keep their height, so nothing needs
    /// measuring again.
    pub fn settle(&mut self) {
        for item in &mut self.items {
            if let Kind::Tool(tool) = &mut item.kind
                && tool.is_open()
            {
                tool.failed = true;
            }
        }
    }

    /// The number of the person's message an item is, counted from 1 among
    /// the tasks, as the host numbers the points a branch starts before.
    pub fn task_number(&self, id: ItemId) -> Option<usize> {
        let mut number = 0;

        for item in &self.items {
            if matches!(item.kind, Kind::Task(..)) {
                number += 1;
            }

            if item.id == id {
                return matches!(item.kind, Kind::Task(..)).then_some(number);
            }
        }

        None
    }

    /// Puts a session's history before what the conversation holds, and
    /// returns how many items that added. Every run a history tells is
    /// over: one in progress started after the history was told.
    pub fn earlier(&mut self, events: &[Event]) -> usize {
        let mut told = Conversation::default();

        for event in events {
            told.apply(event);
        }

        told.settle();

        let count = told.items.len();
        let mut items = Vec::with_capacity(count + self.items.len());

        for item in told.items {
            self.next_id += 1;
            items.push(Item {
                id: self.next_id,
                kind: item.kind,
            });
        }

        items.append(&mut self.items);
        self.items = items;

        count
    }

    /// Streams text into the reply at the end, or starts one.
    fn reply(&mut self, text: &str) -> Change {
        if let Some(Item {
            kind: Kind::Reply(reply),
            ..
        }) = self.items.last_mut()
        {
            reply.push_str(text);

            return Change::Updated(self.items.len() - 1);
        }

        self.push(Kind::Reply(text.to_string()))
    }

    /// Gives its result to the oldest unfinished call of the tool. The
    /// events name the tool but not the call, and calls finish in the
    /// order they started.
    /// The first call of a tool that may still finish, and its row.
    fn open_call(&mut self, name: &str) -> Option<(usize, &mut Tool)> {
        self.items
            .iter_mut()
            .enumerate()
            .find_map(|(index, item)| match &mut item.kind {
                Kind::Tool(tool) if tool.name == name && tool.is_open() => Some((index, tool)),
                _ => None,
            })
    }

    fn finish(&mut self, event: &Event) -> Change {
        let Some((index, tool)) = self.open_call(&event.name) else {
            return Change::Nothing;
        };

        tool.progress.clear();
        tool.result = Some(event.result.clone());
        tool.failed = event.failed;

        Change::Updated(index)
    }
}

impl Tool {
    /// Whether the call may still finish.
    pub fn is_open(&self) -> bool {
        self.result.is_none() && !self.failed
    }
}

/// The tool and the argument that identifies the call, as rumbo's own front
/// ends show it.
fn summary(name: &str, args: Option<&Json>) -> String {
    let identifying = ["command", "path"]
        .iter()
        .find_map(|key| args?.get(key)?.as_str());

    match identifying {
        Some(value) => format!("{name} {}", first_line(value)),
        None => name.to_string(),
    }
}

/// What a call changes in a file, as its arguments say: the text it
/// replaces and the text it puts instead, or the content it writes.
fn change(args: Option<&Json>) -> Vec<Line> {
    let text = |key: &str| args?.get(key)?.as_str();
    let lines = |text: &str, line: fn(String) -> Line| -> Vec<Line> {
        text.lines().map(|each| line(each.to_string())).collect()
    };

    match (text("old"), text("new"), text("content")) {
        (Some(old), Some(new), _) => {
            let mut change = lines(old, Line::Removed);

            change.extend(lines(new, Line::Added));
            change
        }

        (_, _, Some(content)) => lines(content, Line::Added),

        _ => Vec::new(),
    }
}

/// The first line of text, shortened to fit one line of a view.
pub fn first_line(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();

    if line.chars().count() > 160 {
        let cut: String = line.chars().take(160).collect();

        return cut + "...";
    }

    line.to_string()
}

/// The arguments for a person to read: each field by name, and text as it
/// is, so a command or a file's content keeps its lines.
fn layout(args: Option<&Json>) -> String {
    let fields = match args {
        None => return String::new(),
        Some(Json::String(text)) => return text.clone(),
        Some(Json::Object(fields)) => fields,
        Some(args) => return serde_json::to_string_pretty(args).unwrap_or_default(),
    };

    let lines: Vec<String> = fields
        .iter()
        .map(|(name, value)| match value {
            Json::String(text) if text.contains('\n') => format!("{name}:\n{text}"),
            Json::String(text) => format!("{name}: {text}"),
            value => format!("{name}: {value}"),
        })
        .collect();

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn event(value: Json) -> Event {
        serde_json::from_value(value).unwrap()
    }

    fn kinds(conversation: &Conversation) -> Vec<Kind> {
        conversation
            .items()
            .iter()
            .map(|item| item.kind.clone())
            .collect()
    }

    #[test]
    fn a_call_says_what_it_is_doing_until_it_finishes() {
        let mut conversation = Conversation::default();

        conversation.apply(&event(
            json!({"type": "tool_started", "name": "bash", "args": {"command": "make"}}),
        ));

        assert_eq!(
            conversation.apply(&event(
                json!({"type": "tool_progress", "name": "bash", "text": "compiling"})
            )),
            Change::Updated(0)
        );
        assert!(
            matches!(&conversation.items()[0].kind, Kind::Tool(tool) if tool.progress == "compiling")
        );

        conversation.apply(&event(
            json!({"type": "tool_finished", "name": "bash", "result": "ok"}),
        ));

        assert!(
            matches!(&conversation.items()[0].kind, Kind::Tool(tool) if tool.progress.is_empty())
        );

        // Progress of a call that is not open changes nothing.
        assert_eq!(
            conversation.apply(&event(
                json!({"type": "tool_progress", "name": "bash", "text": "late"})
            )),
            Change::Nothing
        );
    }

    #[test]
    fn a_log_says_whose_it_is() {
        let mut conversation = Conversation::default();

        for source in ["provider", "extension", "host"] {
            conversation.apply(&event(
                json!({"type": "log", "source": source, "text": "a line"}),
            ));
        }

        let sources: Vec<Source> = conversation
            .items()
            .iter()
            .filter_map(|item| match &item.kind {
                Kind::Log { source, .. } => Some(source.clone()),
                _ => None,
            })
            .collect();

        assert_eq!(
            sources,
            vec![
                Source::Provider,
                Source::Extension(String::new()),
                Source::Host
            ]
        );
    }

    #[test]
    fn streams_text_into_one_reply_until_something_else_comes() {
        let mut conversation = Conversation::default();

        assert_eq!(
            conversation.push(Kind::Task("say hi".into(), vec![])),
            Change::Inserted(0)
        );
        assert_eq!(
            conversation.apply(&event(json!({"type": "text", "text": "Hi"}))),
            Change::Inserted(1)
        );
        assert_eq!(
            conversation.apply(&event(json!({"type": "text", "text": " there"}))),
            Change::Updated(1)
        );
        assert_eq!(
            conversation.apply(&event(
                json!({"type": "context", "sections": ["environment"]})
            )),
            Change::Inserted(2)
        );
        assert_eq!(
            conversation.apply(&event(json!({"type": "text", "text": "Again"}))),
            Change::Inserted(3)
        );

        assert_eq!(
            kinds(&conversation),
            [
                Kind::Task("say hi".into(), vec![]),
                Kind::Reply("Hi there".into()),
                Kind::Context(vec!["environment".into()]),
                Kind::Reply("Again".into()),
            ]
        );
    }

    #[test]
    fn marks_messages_at_their_visible_rows_after_grouping_and_loading_history() {
        let mut conversation = Conversation::default();
        let tool = event(json!({"type": "tool_started", "name": "read"}));

        conversation.push(Kind::Task("Current\nMore detail".into(), vec![]));
        conversation.apply(&tool);
        conversation.apply(&tool);
        conversation.push(Kind::Reply("Found it".into()));
        conversation.wait("Keep going".into(), vec![]);
        conversation.earlier(&[event(json!({"type": "objective", "text": "Earlier"}))]);

        let marks = conversation.message_marks(&conversation.groups());
        let positions: Vec<_> = marks
            .iter()
            .map(|mark| (mark.row, mark.preview.as_str()))
            .collect();

        assert_eq!(
            positions,
            [(0, "Earlier"), (1, "Current"), (4, "Keep going")]
        );
        assert_eq!(marks[2].id, conversation.row(5).unwrap().0.id);
    }

    #[test]
    fn groups_only_adjacent_tools_without_changing_the_transcript() {
        let mut conversation = Conversation::default();
        let tool = event(json!({"type": "tool_started", "name": "read"}));

        conversation.apply(&tool);
        conversation.apply(&tool);
        conversation.apply(&event(json!({"type": "text", "text": "Found it"})));
        conversation.apply(&tool);
        conversation.wait("Keep going".into(), vec![]);

        let groups = conversation.groups();
        let positions: Vec<_> = groups.iter().map(|row| (row.start, row.len)).collect();

        assert_eq!(positions, [(0, 2), (2, 1), (3, 1), (4, 1)]);
        assert_eq!(conversation.items().len(), 4);
        assert_eq!(groups[0].first, conversation.items()[0].id);
    }

    #[test]
    fn gives_each_result_to_the_oldest_open_call() {
        let mut conversation = Conversation::default();

        conversation.apply(&event(
            json!({"type": "tool_started", "name": "bash", "args": {"command": "ls\nwc -l"}}),
        ));
        conversation.apply(&event(
            json!({"type": "tool_started", "name": "read", "args": {"path": "a.txt"}}),
        ));
        conversation.apply(&event(
            json!({"type": "tool_started", "name": "bash", "args": {"command": "false"}}),
        ));

        assert_eq!(
            conversation.apply(&event(
                json!({"type": "tool_finished", "name": "bash", "result": "a.txt"})
            )),
            Change::Updated(0)
        );
        assert_eq!(
            conversation.apply(&event(
                json!({"type": "tool_finished", "name": "bash", "result": "exit 1", "failed": true})
            )),
            Change::Updated(2)
        );
        assert_eq!(
            conversation.apply(&event(
                json!({"type": "tool_finished", "name": "write", "result": "?"})
            )),
            Change::Nothing
        );

        let Kind::Tool(first) = &conversation.items()[0].kind else {
            panic!("not a tool");
        };

        assert_eq!(first.summary, "bash ls");
        assert_eq!(first.result.as_deref(), Some("a.txt"));
        assert!(!first.failed);
        assert_eq!(first.args, "command:\nls\nwc -l");
        assert!(matches!(&conversation.items()[2].kind, Kind::Tool(tool) if tool.failed));
    }

    #[test]
    fn tells_logs_apart_by_source_and_skips_what_it_does_not_show() {
        let mut conversation = Conversation::default();

        conversation.apply(&event(
            json!({"type": "log", "source": "provider", "text": "rate limited"}),
        ));
        conversation.apply(&event(
            json!({"type": "log", "source": "host", "text": "retrying"}),
        ));

        assert_eq!(
            conversation.apply(&event(json!({"type": "turn", "usage": {"input": 1}}))),
            Change::Nothing
        );
        assert_eq!(
            conversation.apply(&event(json!({"type": "unknown"}))),
            Change::Nothing
        );

        assert_eq!(
            kinds(&conversation),
            [
                Kind::Log {
                    source: Source::Provider,
                    text: "rate limited".into()
                },
                Kind::Log {
                    source: Source::Host,
                    text: "retrying".into()
                },
            ]
        );
    }

    #[test]
    fn records_only_the_runs_that_did_not_finish() {
        let mut conversation = Conversation::default();

        assert_eq!(conversation.end("done", ""), Change::Nothing);

        conversation.apply(&event(json!({"type": "tool_started", "name": "bash"})));

        conversation.end("cancelled", "");
        conversation.end("failed", "the provider is gone");

        assert_eq!(
            kinds(&conversation)[1..],
            [
                Kind::Stopped {
                    cancelled: true,
                    reason: String::new()
                },
                Kind::Stopped {
                    cancelled: false,
                    reason: "the provider is gone".into()
                },
            ]
        );
        assert!(
            matches!(&conversation.items()[0].kind, Kind::Tool(tool) if tool.failed && tool.result.is_none())
        );
    }

    #[test]
    fn tells_a_history_before_what_happens_now() {
        let mut conversation = Conversation::default();

        conversation.push(Kind::Task("now".into(), vec![]));

        let history = [
            event(json!({"type": "objective", "text": "before"})),
            event(json!({"type": "tool_started", "name": "bash"})),
            event(json!({"type": "steer", "text": "faster"})),
            event(json!({"type": "objective", "text": "again"})),
            event(json!({"type": "text", "text": "done"})),
            event(json!({"type": "ended", "status": "failed", "text": "no credit"})),
        ];

        assert_eq!(conversation.earlier(&history), 6);

        let kinds = kinds(&conversation);

        assert_eq!(kinds[0], Kind::Task("before".into(), vec![]));
        assert!(matches!(&kinds[1], Kind::Tool(tool) if tool.failed && tool.result.is_none()));
        assert_eq!(kinds[2], Kind::Steer("faster".into(), vec![]));
        assert_eq!(kinds[3], Kind::Task("again".into(), vec![]));
        assert_eq!(
            kinds[5],
            Kind::Stopped {
                cancelled: false,
                reason: "no credit".into()
            }
        );
        assert_eq!(kinds[6], Kind::Task("now".into(), vec![]));

        let mut ids: Vec<ItemId> = conversation.items().iter().map(|item| item.id).collect();
        ids.sort();
        ids.dedup();

        assert_eq!(ids.len(), 7, "every item keeps an id of its own");
    }

    #[test]
    fn a_closed_call_takes_no_result() {
        let mut conversation = Conversation::default();

        conversation.apply(&event(json!({"type": "tool_started", "name": "bash"})));
        conversation.end("cancelled", "");
        conversation.apply(&event(json!({"type": "tool_started", "name": "bash"})));

        assert_eq!(
            conversation.apply(&event(
                json!({"type": "tool_finished", "name": "bash", "result": "ok"})
            )),
            Change::Updated(2)
        );
    }

    #[test]
    fn lays_out_arguments_by_field() {
        assert_eq!(layout(None), "");
        assert_eq!(layout(Some(&json!("raw"))), "raw");
        assert_eq!(
            layout(Some(
                &json!({"content": "one\ntwo", "offset": 3, "path": "a.txt"})
            )),
            "content:\none\ntwo\noffset: 3\npath: a.txt"
        );
    }

    #[test]
    fn shortens_long_first_lines() {
        let long = "x".repeat(200);

        assert_eq!(first_line("  one\ntwo"), "one");
        assert_eq!(first_line(&long).chars().count(), 163);
    }

    #[test]
    fn shows_what_an_edit_replaces_and_what_a_write_puts() {
        assert_eq!(
            change(Some(
                &json!({"path": "a.rs", "old": "fn a() {}", "new": "fn a() {\n    b();\n}"})
            )),
            [
                Line::Removed("fn a() {}".into()),
                Line::Added("fn a() {".into()),
                Line::Added("    b();".into()),
                Line::Added("}".into()),
            ]
        );
        assert_eq!(
            change(Some(&json!({"path": "b.txt", "content": "hello"}))),
            [Line::Added("hello".into())]
        );
        assert!(change(Some(&json!({"command": "ls"}))).is_empty());
    }

    #[test]
    fn says_how_long_a_followed_run_took_and_the_tools_it_called() {
        let mut conversation = Conversation::default();

        conversation.push(Kind::Task("first".into(), vec![]));
        conversation.apply(&event(json!({"type": "tool_started", "name": "bash"})));
        conversation.end_after("done", "", Some(3));
        conversation.push(Kind::Task("second".into(), vec![]));
        conversation.apply(&event(json!({"type": "tool_started", "name": "read"})));
        conversation.apply(&event(json!({"type": "tool_started", "name": "bash"})));

        assert_eq!(
            conversation.end_after("done", "", Some(12)),
            Change::Inserted(6)
        );
        assert_eq!(
            conversation.items().last().map(|item| item.kind.clone()),
            Some(Kind::Finished {
                seconds: 12,
                tools: 2
            })
        );
        assert_eq!(conversation.end_after("done", "", None), Change::Nothing);
    }

    #[test]
    fn a_history_says_how_long_a_run_took_when_its_session_knows() {
        let mut conversation = Conversation::default();

        conversation.earlier(&[
            event(json!({"type": "objective", "text": "fix the test"})),
            event(json!({"type": "tool_started", "name": "bash", "args": {"command": "ls"}})),
            event(json!({"type": "ended", "status": "done", "took": 12840})),
            event(json!({"type": "objective", "text": "and its docs"})),
            event(json!({"type": "ended", "status": "done"})),
        ]);

        let finished: Vec<Kind> = kinds(&conversation)
            .into_iter()
            .filter(|kind| matches!(kind, Kind::Finished { .. }))
            .collect();

        assert_eq!(
            finished,
            [Kind::Finished {
                seconds: 12,
                tools: 1
            }]
        );
    }

    #[test]
    fn numbers_the_tasks_as_the_host_numbers_branch_points() {
        let mut conversation = Conversation::default();

        conversation.push(Kind::Task("first".into(), vec![]));
        conversation.apply(&event(json!({"type": "text", "text": "ok"})));
        conversation.push(Kind::Steer("faster".into(), vec![]));
        conversation.push(Kind::Task("second".into(), vec![]));

        let ids: Vec<ItemId> = conversation.items().iter().map(|item| item.id).collect();

        assert_eq!(conversation.task_number(ids[0]), Some(1));
        assert_eq!(conversation.task_number(ids[1]), None);
        assert_eq!(conversation.task_number(ids[2]), None);
        assert_eq!(conversation.task_number(ids[3]), Some(2));
    }

    #[test]
    fn a_history_gives_back_the_files_a_person_gave() {
        let dir = std::env::temp_dir().join(format!("rumbo-gui-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("shot.png").to_string_lossy().into_owned();
        std::fs::write(&png, b"png").unwrap();

        let mut conversation = Conversation::default();

        conversation.earlier(&[
            event(json!({"type": "objective", "text": "what is this?", "files": [png, "/srv/plan.pdf"]})),
            event(json!({"type": "steer", "text": "", "files": [png, png]})),
        ]);

        let kinds = kinds(&conversation);

        assert!(
            matches!(&kinds[0], Kind::Task(text, images) if text == "what is this?" && images.len() == 1)
        );
        assert_eq!(kinds[1], Kind::Files(vec!["/srv/plan.pdf".into()]));
        assert!(
            matches!(&kinds[2], Kind::Steer(text, images) if text.is_empty() && images.len() == 2)
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn what_was_told_waits_after_everything_until_the_run_reads_it() {
        let mut conversation = Conversation::default();

        conversation.push(Kind::Task("fix it".into(), vec![]));
        conversation.apply(&event(json!({"type": "text", "text": "Looking"})));

        let (told, change) = conversation.wait("use v2".into(), vec![]);

        assert_eq!(change, Change::Inserted(2));
        assert_eq!(conversation.rows(), 3);
        assert!(matches!(conversation.row(2), Some((item, true)) if item.id == told));

        // What the run says meanwhile goes before it, which stays last.
        assert_eq!(
            conversation.apply(&event(json!({"type": "text", "text": " around"}))),
            Change::Updated(1)
        );
        assert_eq!(
            conversation.apply(&event(json!({"type": "tool_started", "name": "bash"}))),
            Change::Inserted(2)
        );
        assert!(matches!(conversation.row(3), Some((item, true)) if item.id == told));

        // Read, it stays where it is, as a message the run has.
        assert_eq!(conversation.heard(told), Change::Updated(3));
        assert!(matches!(conversation.row(3), Some((item, false)) if item.id == told));
        assert_eq!(conversation.heard(told), Change::Nothing);

        // What comes next goes after it.
        assert_eq!(
            conversation.apply(&event(json!({"type": "text", "text": "Done"}))),
            Change::Inserted(4)
        );
        assert_eq!(
            kinds(&conversation)[3],
            Kind::Steer("use v2".into(), vec![])
        );
    }

    #[test]
    fn a_message_read_before_others_waiting_moves_before_them() {
        let mut conversation = Conversation::default();

        conversation.push(Kind::Task("fix it".into(), vec![]));

        let (first, _) = conversation.wait("one".into(), vec![]);
        let (second, _) = conversation.wait("two".into(), vec![]);

        assert_eq!(conversation.heard(second), Change::Moved { from: 2, to: 1 });
        assert!(matches!(conversation.row(1), Some((item, false)) if item.id == second));
        assert!(matches!(conversation.row(2), Some((item, true)) if item.id == first));
    }

    #[test]
    fn a_message_never_read_is_taken_away_and_given_back() {
        let mut conversation = Conversation::default();

        conversation.push(Kind::Task("fix it".into(), vec![]));

        let (told, _) = conversation.wait("use v2".into(), vec![]);

        conversation.end("cancelled", "");

        let (text, images, change) = conversation.withdraw(told).expect("it was waiting");

        assert_eq!((text.as_str(), images.len()), ("use v2", 0));
        assert_eq!(change, Change::Removed(2));
        assert_eq!(conversation.rows(), 2);
        assert!(conversation.withdraw(told).is_none());
    }
}
