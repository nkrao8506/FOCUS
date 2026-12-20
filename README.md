# FOCUS

FOCUS is a Windows-first productivity tracker built in Rust. It provides a command-line interface, a Ratatui terminal UI, SQLite persistence, task completion history, configurable focus and break timers, and basic productivity summaries.

## Run

```powershell
cargo run -- --help
cargo run
```

Running without a subcommand opens the interactive TUI. The application stores its database at `%LOCALAPPDATA%\FOCUS\focus.sqlite3` on Windows. The database is created and migrated automatically.

## CLI examples

```powershell
cargo run -- projects create --name "Product launch"
cargo run -- projects list
cargo run -- categories create --project <PROJECT_UUID> --name Planning
cargo run -- tasks create --category <CATEGORY_UUID> --title "Draft announcement"
cargo run -- tasks list
cargo run -- tasks complete --id <TASK_UUID>
cargo run -- session start-focus --task <TASK_UUID>
cargo run -- session status
cargo run -- stats --days 7
```

`focus settings show` displays the current timer settings. Use `focus settings set` with `--focus-minutes`, `--short-break-minutes`, `--long-break-minutes`, and `--sessions-until-long-break` to change them; `--sound-enabled false` disables the terminal-bell notification. A focus session can be paused, resumed, or cancelled with the corresponding `focus session` subcommands. `focus session start-next-break` selects a long break after the configured number of completed focus sessions.

## TUI keys

- `Tab`: switch between the Projects and Tasks panes
- `Up` / `Down`: select a project or task in the active pane
- `n`: create a project in the Projects pane, or a task in the Tasks pane
- `t`: edit focus and break timer durations and long-break interval
- `Enter`: open the selected project in the Tasks pane; choose a category when creating a task
- `x`: archive the selected project after confirmation
- `r`: cycle the selected project's priority
- `Space`: complete or reopen the selected task
- `s`: start a focus session for the selected task
- `b`: start the next short or long break
- `p`: pause or resume the active session
- `c`: cancel the active session
- `q` / `Esc`: quit

When creating a task, the TUI lets you choose among the selected project's categories. If it has none, FOCUS creates a `Tasks` category automatically.
