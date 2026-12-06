# rumbo-gui

A desktop window for [rumbo](https://github.com/LiasCode/rumbo), the agent
harness: every project and session in one place, each session as a
conversation, and rumbo's settings, without a terminal.

![The window, laid out as a window of macOS: a sidebar as tall as the window, with the window's buttons, a new session, a search, and every project and its sessions; a toolbar with back and forward, the session shown, the panels, the commands, and the settings; the conversation of the session shown, with tool calls; and the composer, with the files given, the model, the context, and the tokens.](docs/window.svg)

## How it works

![The window speaks rumbo's Agent Frontend Protocol with one rumbo serve per open project, and with one more that only lists every project; the hosts reach the providers, and keep everything in rumbo's files: what you set in config.yaml, and a folder for each session.](docs/how-it-works.svg)

- **Each open project has its own `rumbo serve`.** Its runs go on while
  you look at another project or session.
- **Everything is rumbo's.** Sessions, settings, and providers live in
  rumbo, and the settings show them and change them through rumbo, which
  checks a change before it keeps it. The window keeps only
  its preferences (theme, typeface, conversation width, the sidebar, the
  editor, whether to say when a run ends elsewhere, and from the desktop,
  the projects pinned, and the folders grouped), in
  `rumbo-gui/preferences.json` under `~/.config` (or `$XDG_CONFIG_HOME`).
- **The files are yours.** rumbo keeps the conversation, not the files, so
  the Changes panel shows what Git sees changed in the project's folder,
  and Open in Editor hands it to your editor. The window only reads them.
- **Nothing is hard-coded.** Commands, forms, and pickers come from what
  rumbo, the provider, and your extensions describe, so a new function
  shows up by itself. What a function, or a tool the model called, asks
  you opens a dialog.

## What you can do

- **Work in sessions.** Search them, open one with Ctrl-K or Ctrl-1 … 9,
  rename, branch, compact, export as Markdown, or delete it from its menu.
  Every project is in the sidebar, its sessions newest first, each staying
  where it is when you use it; pin the projects you use most to its top,
  and group those inside one folder under it, as a tree, from a project's
  menu.
  New Session there starts one in your home folder. Each session open is
  a rumbo of its own; Rumbos, in the commands, says what each uses, its
  processes, their memory, and their processor time, and what they use
  together.
- **Go back and forward.** As in a browser, between the sessions, projects,
  and settings you went to, with the arrows in the toolbar, Alt-Left and
  Alt-Right, or the mouse's back and forward buttons.
- **Follow a run.** The model's answer as Markdown, each tool call with
  what it changed in a file, how long it has worked, and how long it took;
  tell it something while it works, or cancel it. A run that failed, was
  cancelled, or was cut short goes on where it stopped with Continue, and
  the sidebar marks its session until then.
- **Give the model files.** Ctrl-V pastes the image in the clipboard into
  the composer; the + button, or dropping them on the composer, gives
  files of any kind. They go with the task, or with what you tell a run,
  by their paths, and the model reads them with its tools; the
  conversation shows an image where you gave it, and names the rest.
- **Name a file with @.** Type `@` and part of a name in the composer:
  the files of the project that match show over it, and Enter gives the
  one chosen with the task and writes its path.
- **Queue the next task.** While a run works, Alt-Enter lines up what you
  wrote instead of telling it to the run. Each task starts when the one
  before is done, even in a session you left; a run that fails or is
  cancelled holds the rest until you go on.
- **See what the model was sent.** Ctrl-Alt-R shows the request of the
  last turn as rumbo sent it, with what each part holds and how much of
  it each takes, and the turns before it.
- **Choose the model.** The picker changes the model and the options the
  session keeps; with Only for the next task, the next task alone uses
  what you chose, and the session keeps what it has.
- **Change your mind.** Edit a message, or ask it again, in a branch that
  starts before it; the session you were in stays as it was.
- **Review the work.** The Changes panel shows the diff of the project's
  folder; the Files panel, its folders and files, each marked with what Git
  says of it and opening in your editor; the Details panel, how full the
  model's context is, the tokens spent, and the skills the model is told
  of.
- **Read files side by side.** Press a file in the Files panel to read
  it there. Its menu, on the pointer's other button, has Split Right and
  Split Down, which show it beside the file you used last or under it,
  and gives the file with your next task. The settings' Files page
  chooses what the tree lists (hidden files, what Git ignores, folders
  first, Git's marks), what a press does, where files show, and whether
  they have line numbers and syntax colors.
- **Leave runs working.** Runs go on in other sessions and projects; the
  window tells you when one ends, and marks its session. Turn on Notify
  from the desktop in the settings, and the desktop tells you when one ends
  while you work in another window; pressing it shows the session.
- **Set everything up without guessing.** The settings have a page for
  the window, the session shown, rumbo, its providers, its extensions, and
  its plugins. Every setting is a row that says what it is for and holds
  what is in force, with its default, each value it takes, and a value of
  your own to choose from; a change applies at once, and rumbo says why
  when it refuses one. Providers, extensions, and plugins are added,
  set up, and removed there, and a search finds any setting by its name.

## Install

```sh
cargo build --release      # the binary is target/release/rumbo-gui
install -Dm644 rumbo-gui.desktop ~/.local/share/applications/rumbo-gui.desktop
                           # with Exec set to the binary's path if it is not on PATH
```

Or have rumbo build it, as a plugin: see [As rumbo's front end](#as-rumbos-front-end).

rumbo must be installed apart: 0.12.0 or later, which speaks version 3 of
the front end protocol, where a person gives files by their paths, and
whose `rumbo sessions -json` lists the sessions. Another one is refused
when the window starts it, saying so.

## Use

```sh
rumbo-gui [--rumbo PATH] [DIR] [-- FLAGS]
```

| Argument | |
|---|---|
| `DIR` | The first project. Without it, the window starts with none. |
| `FLAGS` | Passed to the `rumbo serve` of the first session: `-c`, `-s ID`, `-p`, `-m`, `-o name=value`, or a first task. |
| `--rumbo PATH` | The rumbo executable, when it is not on `PATH`. |

| Key | Does |
|---|---|
| Enter / Shift-Enter | Send the task, or tell the run in progress something / new line |
| Up, Down | What was asked before, in any session of the project |
| Escape | Give up a function of a provider or an extension in progress, else cancel the run; leave the settings |
| Ctrl-K, Ctrl-P | Commands, and the project's sessions to show one |
| Ctrl-N | New session; with no project open, in your home folder |
| Ctrl-1 … Ctrl-9 | The project's sessions, in the order the sidebar lists them |
| Alt-Left, Alt-Right | Back and forward between what was shown |
| Ctrl-B | Show or put away the sidebar |
| Ctrl-F | Search the sessions |
| Ctrl-Shift-G | What changed in the project's folder, as Git sees it |
| Ctrl-Alt-E | Explore project files |
| Ctrl-Alt-B | The session's details: its context, tokens, and skills |
| Ctrl-Alt-R | What the last turn sent the provider |
| Alt-Enter | Queue what is written, to start when the run is done |
| @ | In the composer, name a file of the project and give it |
| Ctrl-Shift-E | Open the project in your editor |
| Ctrl-O | Open a project |
| Ctrl-, | Settings |

The settings' Keyboard page lists them too.

Closing the window ends every `rumbo serve` it started; a run in progress
is cancelled and recorded.

## As rumbo's front end

rumbo can start the window itself, as it starts its terminal UI. The window
then works only in that rumbo's project, and closes with it. That rumbo is
the session it started in; the window starts a rumbo of its own for each
other session of the project it shows.

It is a rumbo plugin, `gui`, which brings the front end `gui`. With a rumbo
later than 0.9, which builds a plugin where it is added, and cargo:

```sh
rumbo plugin add <address of this repository>   # or the path of a copy of it
rumbo -f gui "a task"      # or: rumbo system set frontend gui
```

rumbo copies the repository and builds it (`plugin.yaml` says how), which
takes a while the first time. `rumbo plugin update gui` brings it up to
date and builds it again. The window it built is also the one to start by
itself: `rumbo plugin show gui` says where the copy is, and the binary is
its `target/release/rumbo-gui`.

If you registered it by hand before, as `gui`, the plugin is refused while
that registration is there. Take out the line `command:` under
`frontends:`, `gui:` in rumbo's `config.yaml`, and add the plugin: what you
set for it is kept. Without plugins, register the binary you built:

```sh
rumbo frontend add gui /path/to/rumbo-gui --attached --rumbo '{self}'
rumbo -f gui "a task"      # or: rumbo system set frontend gui
```

## Development

[AGENTS.md](AGENTS.md) has the checks every change runs, and
[docs/architecture.md](docs/architecture.md) how the parts fit. Built with
Rust and [GPUI](https://github.com/zed-industries/zed), with the
components in `crates/ui`; `cargo run --release -p overview` shows them.
