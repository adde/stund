# Stund

Stund (Swedish for "a while") is a local, single-user time tracker in the style of Toggl. You start and stop a timer, classify the time by client, project and activity, and export a date range as a CSV file that imports into Tidig without adjustment — the same format [ttsync](https://github.com/adde/ttsync) produces. Everything is stored in one SQLite file on your machine; nothing is sent anywhere.

The logic is a Rust library (`stund-core`). It is used through a desktop app (Tauri, with a Svelte frontend) and through the `stund` command-line tool; both work on the same database. The app is built for macOS and has so far only been run in a browser against mock data — see the build notes in `plan/` for what remains to be checked on a Mac.

## Build and run

You need a current stable Rust toolchain (`rustup`) and a C compiler; SQLite is compiled in.

```sh
make check                      # format check, lints and all tests
cargo run -p stund-cli -- --help
cargo install --path crates/stund-cli   # puts `stund` on your PATH
```

## The desktop app

```sh
make web    # the frontend in a browser, against mock data
make dev    # the real window (macOS)
```

Four views: **Timer** (start, stop, the entries by day, add and edit entries), **Projects** and **Activities** (the names used in the export), and **Export** (pick a period, see exactly what will be written, save the CSV).

## Using the command-line tool

```sh
stund client add "Acme AB"
stund project add "Acme AB" Webshop

stund start -p webshop -t PROJ-123 Did some work   # start a timer
stund status
stund stop

stund add -d 2026-12-08 -s 9 -e 1030 -p webshop Planning   # add time afterwards
stund add -s 13 --duration 1h30m -a Möte Standup

stund list                      # this week, by day
stund export                    # this week → time-entries.csv
stund export -s 2026-12-01 -e 2026-12-07 -o week49.csv
```

`stund <command> --help` describes every option. Times can be typed as `9`, `930` or `09:30`; durations as `1:30`, `1.5` or `1h 30m`. Typing `PROJ-123 | Did some work` as the description sets the ticket number, as in ttsync.

Client, project and activity names are exported exactly as you typed them, so they must match the names in Tidig. Entries without a project, and a timer that is still running, are left out of the export and listed in its summary.

## Where the data lives

| OS | Database file |
|----|---------------|
| macOS | `~/Library/Application Support/stund/stund.sqlite3` |
| Linux | `~/.local/share/stund/stund.sqlite3` |

Set the `STUND_DB` environment variable, or pass `--db <PATH>`, to use another file. Before a newer version of Stund changes the layout of an existing database it saves a copy next to it, named `stund.sqlite3.bak-v<old version>`.

## Development

The build plan in [plan/](plan/README.md) is the specification: one file per step, each with its acceptance criteria and, at the bottom, notes on where the build deviated from it.

```
crates/stund-core   all rules: storage, catalog, entries, timer, export
crates/stund-cli    the `stund` command: argument parsing and text output only
app/                the desktop app: Svelte frontend, Tauri backend in app/src-tauri
```

The desktop app needs Node and pnpm (versions are pinned in `mise.toml`). `make web` runs the frontend in a browser against mock data at http://localhost:1420; `make dev` opens the real window (macOS).
