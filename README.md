# Stund

Stund (Swedish for "a while") is a local, single-user time tracker for macOS in the style of Toggl. You start and stop a timer, classify the time by client, project and activity, and export a date range as a CSV file that imports into Tidig without adjustment — the same format [ttsync](https://github.com/adde/ttsync) produces.

Everything is stored in one SQLite file on your machine. The app makes no network requests.

![The Timer view in light and dark mode](docs/timer.png)

## Install

You need:

- Rust, installed with [rustup](https://rustup.rs)
- Node and pnpm, in the versions pinned in `mise.toml` (`mise install` gets both)
- the Xcode command line tools (`xcode-select --install`)

```sh
make install        # builds Stund.app and puts it in /Applications
make install-cli    # optional: puts the `stund` command in ~/.cargo/bin
```

`make app` builds the bundle without installing it; it ends up in `target/release/bundle/macos/Stund.app`.

The bundle is signed ad hoc, which is enough on the Mac that built it. If you copy it to another Mac, right-click it and choose Open the first time, or run `xattr -dr com.apple.quarantine Stund.app`.

## Use

**Timer.** Type what you are working on and press Enter. Pick a project and an activity before or while the timer runs; changes are saved at once. The timer is a row in the database, not a process, so it keeps counting while the app is closed. Click the elapsed time to move the start.

**Ticket numbers.** Typing `PROJ-123 | Did some work` as the description puts `PROJ-123` in the ticket field, as in ttsync.

**Adding and editing entries.** `Add entry` opens a dialog with date, start, end and duration. The three time fields follow each other: change the duration and the end moves. Times can be typed as `9`, `930` or `09:30`, durations as `1:30`, `1.5` or `1h 30m`. Hover a row in the list to continue, edit or delete it.

**Clients, projects and activities.** The Projects and Activities views hold the names used in the export. They are exported exactly as written, so they must match the names in Tidig. A project or activity that has entries cannot be deleted; archive it instead and it stops being offered for new entries.

**Import from Tidig.** Instead of typing the names, paste them. In Tidig's web page, open the browser's inspector, find the response that lists the customers and activities, copy it, and paste it under `Import from Tidig…` in the Projects view. The app shows what it will add and rename before anything is written. A customer's projects come in a response of their own; paste them the same way, one customer at a time, after the customers. Importing again later picks up new and renamed items. Nothing is ever deleted.

**Export.** Pick a period, check the preview, and choose `Export CSV…`. Entries without a project and a timer that is still running are left out; the view lists them and lets you fix them on the spot.

| Shortcut | Does |
|----------|------|
| `Cmd+1` … `Cmd+4` | Timer, Projects, Activities, Export |
| `Cmd+N` | Add an entry |
| `Enter` or `Cmd+Enter` | Save the entry dialog |
| `Cmd+E` | Export, in the Export view |
| `Escape` | Close a dialog or a menu |

## Export format

The file is UTF-8 without a byte-order mark, comma-separated, with one row per entry and the newest first. **Each entry is rounded up to the next half hour on its own**, so an entry of 1 minute and one of 30 minutes both become `0.5`. An entry without an activity gets the default activity.

```
Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning
2026-12-09,Normal,0.5,Acme AB,Webshop,Möte,,Daily
2026-12-08,Normal,3.5,Acme AB,Webshop,Programmering,WEB-215,"Orderhistorik, paginering"
```

The full rules are in [plan/05-csv-export.md](plan/05-csv-export.md).

## Your data

The database is `~/Library/Application Support/stund/stund.sqlite3` (on Linux `~/.local/share/stund/stund.sqlite3`). The app and the command-line tool share it and may be open at the same time.

- **Backup:** copy `stund.sqlite3` while the app is closed. While it is open, copy the three files `stund.sqlite3`, `stund.sqlite3-wal` and `stund.sqlite3-shm` together.
- **Another file:** set the `STUND_DB` environment variable, or pass `--db <PATH>` to the command-line tool.
- **Upgrades:** before a newer version of Stund changes the layout of the database, it saves a copy next to it named `stund.sqlite3.bak-v<old version>`. The Tidig import did this once, so a database from before it has a `stund.sqlite3.bak-v1`.

## Command-line tool

`stund` does the same things from a terminal, on the same database.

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

| Command | Does |
|---------|------|
| `status`, `start`, `stop` | The timer |
| `add` | Add a finished entry |
| `list` | Entries by day; this week unless told otherwise |
| `export` | Write the CSV; this week unless told otherwise |
| `clients`, `projects`, `activities` | List the catalog |
| `client add`, `project add`, `activity add` | Add to the catalog |

`stund <command> --help` describes every option. Renaming, archiving and deleting are done in the app.

## Development

```sh
make check    # format check, lints, all Rust and frontend tests, production build
make dev      # the app with live reload
make web      # the frontend alone in a browser, against mock data: http://localhost:1420
```

While developing, point `STUND_DB` at a scratch file so that your real data is left alone:

```sh
STUND_DB=/tmp/stund-dev.sqlite3 make dev
```

```
crates/stund-core   all rules: storage, catalog, entries, timer, export
crates/stund-cli    the `stund` command: argument parsing and text output only
app/                the desktop app: Svelte frontend, Tauri backend in app/src-tauri
plan/               the specification, one file per build step
```

The window code of `stund-app` is behind the Cargo feature `gui`, which the Tauri CLI turns on. Without it the workspace builds and tests on a machine that has no webview libraries.

[plan/](plan/README.md) is the specification: each step has its acceptance criteria and, at the bottom, notes on where the build deviated from it.
