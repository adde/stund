# 02 — Database

**Goal:** `stund-core` can open (and create) the SQLite file, bring it to the current schema version, and expose a `Db` handle that the following steps add methods to.

**Depends on:** 01.

## The `Db` handle (`stund-core/src/db.rs`)

```rust
pub struct Db {
    conn: rusqlite::Connection,   // pub(crate)
}

impl Db {
    /// Opens or creates the file, applies pragmas, runs pending migrations.
    pub fn open(path: &Path) -> Result<Db>;
    /// Same, in memory. Used by every test.
    pub fn open_in_memory() -> Result<Db>;
    /// `open(&default_db_path()?)`.
    pub fn open_default() -> Result<Db>;
    /// Value of `PRAGMA data_version`. Changes when another connection commits.
    pub fn data_version(&self) -> Result<i64>;
    /// Value of `PRAGMA user_version`.
    pub fn schema_version(&self) -> Result<u32>;
}
```

Later steps add `impl Db` blocks in their own modules (`catalog.rs`, `entries.rs`, …). Methods that write more than one statement take `&mut self` and use a transaction; single-statement methods take `&self`.

### Pragmas applied on every open

```sql
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;      -- skipped for in-memory databases
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
```

`foreign_keys` is per connection and off by default in SQLite. A test must prove it is on.

## Migrations

- Files in `stund-core/src/migrations/`, named `001_initial.sql`, `002_….sql`, embedded with `include_str!` into `const MIGRATIONS: &[&str]`.
- The schema version is stored in `PRAGMA user_version`. Version `n` means migrations `1..=n` have run.
- On open: read `user_version`; for each migration with index ≥ `user_version`, run it and set `user_version` inside **one transaction per migration** (`execute_batch` inside a `Transaction`, then `pragma_update`, then commit).
- If `user_version` is **greater** than `MIGRATIONS.len()`, return `Error::Validation("This database was created by a newer version of Stund.")` and do not touch the file.
- **Backup before upgrading an existing file:** if the file existed, `user_version > 0`, and migrations are pending, copy it to `<name>.bak-v<old version>` before running them. A fresh file (version 0) is not backed up.
- A migration that has shipped is never edited. Schema changes are new files.

## Schema — `001_initial.sql`

```sql
CREATE TABLE clients (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL
);

CREATE TABLE projects (
    id         INTEGER PRIMARY KEY,
    client_id  INTEGER NOT NULL REFERENCES clients(id) ON DELETE RESTRICT,
    name       TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    color      TEXT    NOT NULL,
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    UNIQUE (client_id, name)
);

CREATE TABLE activities (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL
);

CREATE TABLE time_entries (
    id          INTEGER PRIMARY KEY,
    project_id  INTEGER REFERENCES projects(id)   ON DELETE RESTRICT,
    activity_id INTEGER REFERENCES activities(id) ON DELETE RESTRICT,
    ticket      TEXT    NOT NULL DEFAULT '',
    description TEXT    NOT NULL DEFAULT '',
    start_ts    INTEGER NOT NULL,
    end_ts      INTEGER,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    CHECK (end_ts IS NULL OR end_ts >= start_ts)
);

CREATE INDEX idx_time_entries_start   ON time_entries (start_ts);
CREATE INDEX idx_time_entries_project ON time_entries (project_id);

-- At most one running entry: every row in this partial index has the key 1.
CREATE UNIQUE INDEX idx_time_entries_single_running
    ON time_entries ((end_ts IS NULL)) WHERE end_ts IS NULL;

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

-- Seed data
INSERT INTO activities (name, created_at) VALUES
    ('Programmering', CAST(strftime('%s', 'now') AS INTEGER)),
    ('Möte',          CAST(strftime('%s', 'now') AS INTEGER));

INSERT INTO settings (key, value)
    SELECT 'default_activity_id', CAST(id AS TEXT) FROM activities WHERE name = 'Programmering';
```

### Notes on the schema

- **All timestamps are UTC unix seconds** (`INTEGER`). Second resolution is enough. `end_ts IS NULL` means the entry is running.
- **Names are unique at the binary level in SQL.** Case-insensitive uniqueness ("Möte" vs "MÖTE") is enforced in Rust in step 03, because SQLite's `NOCASE` collation only folds ASCII and would miss å, ä, ö.
- **`project_id` and `activity_id` are nullable.** A timer can be started before it is classified.
- **A project always has a client.** That is what lets the export assume `Kund` is present whenever `Projekt` is.
- **`ON DELETE RESTRICT` everywhere.** Nothing cascades. Things that are in use are archived, not deleted (step 03).
- **Seeded activities:** `Programmering` is ttsync's hard-coded default activity. `Möte` is a convenience. Both can be renamed or removed by the user; they must match the activity names in Tidig.
- **`settings` keys** used by this plan:

  | Key | Value | Set by |
  |-----|-------|--------|
  | `default_activity_id` | activity id as text | seed, step 03 |
  | `last_export_dir` | directory path | step 11 |

## Settings API (`stund-core/src/settings.rs`)

```rust
impl Db {
    pub fn get_setting(&self, key: &str) -> Result<Option<String>>;
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()>;   // upsert
    pub fn delete_setting(&self, key: &str) -> Result<()>;
}
```

## Tests (all against `open_in_memory` unless stated)

- Fresh database ends at `schema_version() == MIGRATIONS.len()`.
- Opening the same temp file twice runs migrations once; seed rows are not duplicated.
- Foreign keys are enforced: inserting a project with a non-existent `client_id` fails.
- Inserting two rows with `end_ts IS NULL` fails; inserting a second one after the first got an `end_ts` succeeds.
- `end_ts < start_ts` is rejected by the check constraint.
- A file whose `user_version` is higher than known is refused and left unmodified (compare bytes or modification time).
- Backup: create a temp file at version 1, add a throw-away second migration through a test-only constructor that accepts a custom migration list (`Db::open_with_migrations(path, &[..])`, `pub(crate)`), reopen, and assert `<file>.bak-v1` exists.
- Settings: get of a missing key is `None`; set then get round-trips; set twice overwrites.
- Seed: two activities exist and `default_activity_id` points at `Programmering`.
- `data_version()` changes after a second connection to the same temp file commits a write.

## Acceptance criteria

- [x] All tests above exist and pass.
- [x] `cargo run -p stund-cli` creates the database file at the printed path and a second run leaves it unchanged.
- [x] `sqlite3 <path> .schema` (if the tool is installed) shows the five tables and three indexes.
- [x] `make check` passes.

## Out of scope

Typed model structs and any query beyond settings — those arrive with the step that needs them.

## Build notes

- **Backup uses `VACUUM INTO`**, not a file copy. A plain copy of the main file can miss changes that are still in the write-ahead log when another process has the database open; `VACUUM INTO` writes a consistent copy. The result is the same: `<name>.bak-v<old version>` next to the database, holding the data as it was before the upgrade. An older backup with the same name is replaced.
- **Migrations take the write lock first** (`BEGIN IMMEDIATE`) and re-read `user_version` inside the transaction, so the GUI and the CLI opening a fresh file at the same moment cannot both run a migration.
- **The "newer version" check runs before `journal_mode = WAL` is set**, because that pragma writes to the file. The test compares the file's bytes before and after.
- **`sqlite3` is not installed on the build machine.** The schema check was done with Python's `sqlite3` module against a database created by the CLI (five tables, three `idx_…` indexes, WAL mode), and a unit test asserts the same counts.
- Extra tests beyond the list: a failing migration leaves the file at its old version; files use WAL mode.
