# Stund

Stund (Swedish for "a while") is a local, single-user time tracker in the style of Toggl. You start and stop a timer, classify the time by client, project and activity, and export a date range as a CSV file that imports into Tidig without adjustment — the same format [ttsync](https://github.com/adde/ttsync) produces. Everything is stored in one SQLite file on your machine; nothing is sent anywhere.

## Build and run

You need a current stable Rust toolchain (`rustup`) and a C compiler; SQLite is compiled in.

```sh
make check              # format check, lints and all tests
cargo run -p stund-cli  # prints the version and the database path
```

## Where the data lives

| OS | Database file |
|----|---------------|
| macOS | `~/Library/Application Support/stund/stund.sqlite3` |
| Linux | `~/.local/share/stund/stund.sqlite3` |

Set the `STUND_DB` environment variable to use another file.

## Development

The build plan in [plan/](plan/README.md) is the specification: one file per step, each with its acceptance criteria and, at the bottom, notes on where the build deviated from it.

```
crates/stund-core   all rules of the app
crates/stund-cli    the `stund` command
```
