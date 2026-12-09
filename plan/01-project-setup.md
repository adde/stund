# 01 — Project setup

**Goal:** an empty but complete Cargo workspace for the headless part: the core and CLI crates, shared lint and test commands, the error type, and the function that decides where the database file lives. Nothing user-visible yet. The desktop app (`app/`) is created in step 07.

**Depends on:** nothing.

## Prerequisites on the build machine

The Linux/WSL machine this plan was written on has **no Rust toolchain installed**. Install it first:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"
rustup component add clippy rustfmt
```

Tauri 2.13 needs Rust 1.92 or newer; current stable satisfies that.

- **macOS:** Xcode command line tools (`xcode-select --install`).
- **Linux / WSL:** `sudo apt install -y build-essential pkg-config`. The webview libraries are only needed from step 07 on and are listed there.

Node and pnpm are not needed until step 07.

## Deliverables

### Workspace

`Cargo.toml` at the repository root:

```toml
[workspace]
resolver = "2"
members = ["crates/stund-core", "crates/stund-cli"]   # step 07 adds "app/src-tauri"

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"

[workspace.dependencies]
# filled by `cargo add` — see below

[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }

[profile.release]
lto = "thin"
strip = true
```

Each crate's `Cargo.toml` uses `version.workspace = true`, `edition.workspace = true`, and `[lints] workspace = true`.

`rust-toolchain.toml`:

```toml
[toolchain]
channel = "stable"
components = ["clippy", "rustfmt"]
```

### Crates

| Crate | Kind | Binary name | Purpose in this step |
|-------|------|-------------|----------------------|
| `stund-core` | lib | — | `error.rs`, the data-location function, placeholder modules |
| `stund-cli` | bin | `stund` | `main` that prints the version and the database path |

### Dependencies

Add with `cargo add` so the current versions are resolved. Declare them once under `[workspace.dependencies]` and reference them from the crates with `dep.workspace = true`.

| Crate | Used by | Features | Version on 2026-12-09 |
|-------|---------|----------|------------------------|
| `rusqlite` | core | `bundled`, `chrono` | 0.43 |
| `chrono` | core, cli (later app) | `serde` | 0.4.45 |
| `serde` | core (later app) | `derive` | 1.0 |
| `thiserror` | core | — | 2.0 |
| `directories` | core | — | 6.0 |
| `clap` | cli | `derive` | 4.6 |
| `anyhow` | cli | — | 1.0 |
| `tempfile` | dev (core, cli) | — | 3.27 |
| `assert_cmd` | dev (cli) | — | 2.2 |
| `serde_json` | dev (core) | — | 1.0 |

The `csv` crate is deliberately **not** used; step 05 explains why. Tauri and its plugins are added in step 07.

### Serialisation convention (applies to every model struct in later steps)

The desktop app sends core structs to the frontend as JSON, so every public data struct and enum in `stund-core/src/model.rs`, `export.rs` and `entry_form.rs` derives `serde::Serialize` and `serde::Deserialize` with:

- `#[serde(rename_all = "camelCase")]` on structs and enums — `client_id` becomes `clientId`, `SkipReason::NoProject` becomes `"noProject"`.
- `DateTime<Utc>` fields as **unix seconds** (numbers): `#[serde(with = "chrono::serde::ts_seconds")]`, and `ts_seconds_option` for `Option<DateTime<Utc>>`.
- `NaiveDate` in its default form, the string `"YYYY-MM-DD"`.
- `Option<T>` as `null` when empty (the default).

The step files show struct definitions without these attributes to keep them readable; they are implied. Each step that adds structs includes one JSON-shape test.

### Error type (`stund-core/src/error.rs`)

```rust
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// Input that the user can correct. The message is shown as-is in the UI.
    #[error("{0}")]
    Validation(String),
    #[error("{entity} {id} not found")]
    NotFound { entity: &'static str, id: i64 },
    /// A name that already exists.
    #[error("{0}")]
    Conflict(String),
    /// Delete refused because other rows reference the item.
    #[error("{0}")]
    InUse(String),
}

pub type Result<T> = std::result::Result<T, Error>;
```

`Validation`, `Conflict` and `InUse` messages are full sentences written for the end user, e.g. `A client named "Acme AB" already exists.` The GUI and CLI print them unchanged. `Db` and `Io` are unexpected and are shown with a generic prefix.

### Data location (`stund-core/src/db.rs`, function only)

```rust
/// Path of the database file.
/// 1. `STUND_DB` environment variable, if set and non-empty.
/// 2. Otherwise `<data dir>/stund.sqlite3`.
pub fn default_db_path() -> Result<PathBuf>
```

The data directory comes from `directories::ProjectDirs::from("", "", "stund")` → `data_dir()`:

| OS | Path |
|----|------|
| macOS | `~/Library/Application Support/stund/stund.sqlite3` |
| Linux | `~/.local/share/stund/stund.sqlite3` |

The function creates the directory if missing. It does not open the file.

The desktop app uses this same function, not Tauri's own app-data directory, so the app and the CLI always share one database.

### Housekeeping

- `git init` (the directory is not a repository yet). Commit only if the user has asked for commits.
- `.gitignore`: `target/`, `node_modules/`, `app/dist/`, `*.sqlite3`, `*.sqlite3-wal`, `*.sqlite3-shm`, `*.sqlite3.bak-*`, `.DS_Store`, `.env`.
- `Makefile`:

  | Target | Command |
  |--------|---------|
  | `check` | fmt check + clippy with `-D warnings` + tests (the Rust commands from the plan README; step 07 appends the frontend commands) |
  | `test` | `cargo test --workspace` |
  | `cli` | `cargo run -p stund-cli --` (arguments via `ARGS=`) |

- Root `README.md`: one paragraph on what the app is, how to build and run, where the data lives, and a pointer to `plan/`. It is extended in step 12.

## Tests

- `default_db_path` returns the override when `STUND_DB` is set. Environment variables are process-global, so keep this in a single test function that sets and then removes the variable, and do not test the non-override branch against the real home directory beyond asserting the file name ends with `stund.sqlite3`.

## Acceptance criteria

- [x] `make check` passes from a clean checkout.
- [x] `cargo run -p stund-cli` prints a version line and a database path.
- [x] `cargo tree -p stund-core` contains neither `tauri` nor `clap`.
- [x] No file is created outside the repository except the data directory.

## Out of scope

Schema, any real logic, the desktop app, icons, bundling.

## Build notes

Built 2026-12-09 on Linux (WSL), Rust 1.100.1.

- **Toolchain.** Rust was installed with rustup as described above (minimal profile plus `clippy` and `rustfmt`). The installer added `. "$HOME/.cargo/env"` to `~/.bashrc` and `~/.profile`.
- **Test of `default_db_path`.** `std::env::set_var` is `unsafe` in edition 2024 and the workspace forbids `unsafe`, so a test cannot set `STUND_DB` in its own process. The decision is in a private function `db_path_for(Option<OsString>)` that takes the variable's value; a unit test covers it, and a CLI test (`the_database_location_can_come_from_the_environment`) sets the real variable for a child process.
- **Directory creation.** `default_db_path` also creates the parent directory of a `STUND_DB` override, not only the default data directory, so pointing the variable at a new folder works.
- **`chrono-tz`** (dev-dependency for step 04) is declared in the workspace next to the others.
- **`.gitattributes`** with `*.csv -text` was added here rather than in step 05.
- **`cargo run -p stund-cli` without a command** still prints the version and the database path after step 06 added the commands (see the notes there).
- A `LICENSE` file with the MIT text was added afterwards, on the user's decision.
