# 03 — Clients, projects, activities

**Goal:** the core API for the catalog: create, rename, archive, delete and list clients, projects and activities, with all naming rules enforced in one place.

**Depends on:** 02.

## Model (`stund-core/src/model.rs`)

All structs here follow the serialisation convention from step 01 (serde, camelCase).

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client   { pub id: i64, pub name: String, pub archived: bool }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project  { pub id: i64, pub client_id: i64, pub name: String,
                      pub color: String, pub archived: bool }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity { pub id: i64, pub name: String, pub archived: bool }

/// One client with its projects — the shape the project picker needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientWithProjects { pub client: Client, pub projects: Vec<Project> }
```

## Rules

### Names (clients, projects, activities)

A shared `fn normalize_name(input: &str, what: &str) -> Result<String>`:

1. Trim leading and trailing whitespace; collapse internal runs of whitespace (including tabs and newlines) to a single space.
2. Empty after trimming → `Validation("<What> name cannot be empty.")`.
3. Longer than 100 characters (`chars().count()`) → `Validation("<What> name cannot be longer than 100 characters.")`.

Otherwise the name is stored exactly as typed. **The app never changes case or characters**, because names must match Tidig exactly.

### Uniqueness

Compared case-insensitively with `str::to_lowercase()` on the normalized name (this handles å, ä, ö, which SQLite's `NOCASE` does not):

| Item | Unique within |
|------|---------------|
| Client | all clients, archived included |
| Project | its client, archived included |
| Activity | all activities, archived included |

A clash → `Conflict` with the message `A client named "Acme AB" already exists.` (analogous for activities; for projects mention the client: `Acme AB already has a project named "Webshop".`). Renaming an item to a different capitalisation of its own name is allowed.

Implementation: load the candidate names in the scope and compare in Rust. The tables are tiny.

### Archive versus delete

| Action | Allowed when | Otherwise |
|--------|--------------|-----------|
| Delete client | it has no projects | `InUse("Acme AB still has projects. Delete or move them first, or archive the client.")` |
| Delete project | no time entry references it | `InUse("Webshop is used by 12 time entries. Archive it instead.")` |
| Delete activity | no time entry references it | `InUse(...)` analogous |
| Archive / unarchive | always | — |

Check the condition with a `COUNT(*)` first and return the friendly error; the `RESTRICT` foreign keys are the backstop.

Archiving hides an item from pickers and default lists. It changes nothing about existing entries or the export. Archiving a client does not modify its projects' `archived` flag; instead, projects of an archived client are treated as hidden by `project_tree(false)`.

### Default activity

- Stored in the setting `default_activity_id`.
- Used to preselect the activity for new timers and manual entries (steps 08–09) and as the exported activity for entries that have none (step 05).
- Deleting the default activity also deletes the setting. Archiving it leaves the setting in place.
- `default_activity()` returns `None` when the setting is missing or points at a row that no longer exists.

### Project colours

`pub const PROJECT_COLORS: [&str; 12]`:

```
#3B82F6 #EF4444 #10B981 #F59E0B #8B5CF6 #EC4899
#14B8A6 #F97316 #6366F1 #84CC16 #06B6D4 #A855F7
```

When `create_project` is called without a colour, use `PROJECT_COLORS[(number of existing projects) % 12]`. A supplied colour must match `^#[0-9A-Fa-f]{6}$` → otherwise `Validation("Colour must look like #3B82F6.")`; store it upper-cased.

## API (`stund-core/src/catalog.rs`)

```rust
impl Db {
    // Clients
    pub fn create_client(&self, name: &str) -> Result<Client>;
    pub fn rename_client(&self, id: i64, name: &str) -> Result<Client>;
    pub fn set_client_archived(&self, id: i64, archived: bool) -> Result<()>;
    pub fn delete_client(&self, id: i64) -> Result<()>;
    pub fn get_client(&self, id: i64) -> Result<Client>;
    pub fn list_clients(&self, include_archived: bool) -> Result<Vec<Client>>;

    // Projects
    pub fn create_project(&self, client_id: i64, name: &str, color: Option<&str>) -> Result<Project>;
    /// Any `None` field is left unchanged. Moving to another client re-checks uniqueness there.
    pub fn update_project(&self, id: i64, change: ProjectChange) -> Result<Project>;
    pub fn set_project_archived(&self, id: i64, archived: bool) -> Result<()>;
    pub fn delete_project(&self, id: i64) -> Result<()>;
    pub fn get_project(&self, id: i64) -> Result<Project>;
    /// Clients with their projects. Sorted by client name, then project name,
    /// both case-insensitively. With `include_archived == false`, archived clients
    /// and archived projects are left out, and so are clients that end up with
    /// no projects *because of the filter*. Clients that simply have no projects
    /// yet are kept (the management screen needs them).
    pub fn project_tree(&self, include_archived: bool) -> Result<Vec<ClientWithProjects>>;
    pub fn project_entry_count(&self, id: i64) -> Result<i64>;

    // Activities
    pub fn create_activity(&self, name: &str) -> Result<Activity>;
    pub fn rename_activity(&self, id: i64, name: &str) -> Result<Activity>;
    pub fn set_activity_archived(&self, id: i64, archived: bool) -> Result<()>;
    pub fn delete_activity(&self, id: i64) -> Result<()>;
    pub fn list_activities(&self, include_archived: bool) -> Result<Vec<Activity>>;
    pub fn activity_entry_count(&self, id: i64) -> Result<i64>;
    pub fn default_activity(&self) -> Result<Option<Activity>>;
    pub fn set_default_activity(&self, id: i64) -> Result<()>;
}

#[derive(Debug, Default, Clone)]
pub struct ProjectChange {
    pub client_id: Option<i64>,
    pub name: Option<String>,
    pub color: Option<String>,
}
```

Behaviour common to all:

- An unknown id → `NotFound { entity: "client" | "project" | "activity", id }`.
- `created_at` is written with SQL `strftime('%s','now')`. It is bookkeeping only; no logic or test depends on it, so the "core never reads the clock" rule is not affected.
- Sorting is done in Rust with `to_lowercase()` keys.

`project_entry_count` and `activity_entry_count` query `time_entries`, which exists in the schema already even though the entry API arrives in step 04. Tests for the "in use" paths insert rows into `time_entries` with raw SQL.

## Tests

Names
- `"  Acme   AB \n"` is stored as `"Acme AB"`.
- Empty and whitespace-only names are rejected; a 101-character name is rejected; a 100-character name made of `ö` is accepted.
- `"Möte"` then `"MÖTE"` → `Conflict`. `"acme ab"` when `"Acme AB"` exists → `Conflict`.
- Renaming `"Acme AB"` to `"ACME AB"` on the same row succeeds.
- The same project name under two different clients is fine; twice under one client is a `Conflict`.

Clients and projects
- Delete a client with a project → `InUse`; after deleting the project → succeeds.
- Delete a project referenced by an entry → `InUse` with the count in the message.
- `update_project` moving a project to a client that already has that name → `Conflict`; to one that does not → succeeds and `project_tree` reflects it.
- `project_tree(false)` hides archived projects, hides archived clients with all their projects, keeps a client with zero projects; `project_tree(true)` returns everything.
- Order: clients `["beta", "Alpha", "Åre"]` come back as `Alpha, beta, Åre` (plain lowercase ordering, no locale collation).
- Colours: default assignment cycles through the palette; `"#abcdef"` is stored as `"#ABCDEF"`; `"blue"` is rejected.

Serialisation
- A `Project` serialises to JSON with exactly the keys `id`, `clientId`, `name`, `color`, `archived`.

Activities
- Seeded default is `Programmering`.
- `set_default_activity` to an unknown id → `NotFound`.
- Deleting the default activity removes the setting; `default_activity()` is then `None`.
- Delete an activity referenced by an entry → `InUse`.

## Acceptance criteria

- [x] Every function in the API section exists with the stated signature and behaviour.
- [x] All listed tests pass.
- [x] No SQL for these tables exists outside `catalog.rs`.
- [x] `make check` passes.

## Out of scope

Any UI. Entry queries. Merging two clients or projects into one.

## Build notes

- **`get_activity(id)`** was added to the public API (the plan lists `get_client` and `get_project` only); entry validation in step 04 needs it.
- **"No SQL for these tables outside `catalog.rs`"** holds for writes and catalog queries. `entries.rs` reads `projects`, `clients` and `activities` in the one joined `SELECT` that step 04 prescribes for `EntryDetails`.
- **Messages use the singular for one entry:** `Webshop is used by 1 time entry. Archive it instead.`
- **`project_entry_count` and `activity_entry_count`** return `NotFound` for an unknown id, like the rest of the API.
- **Sorting** uses the lowercased name, then the exact name, then the id, so the order is fully determined.
- The catalog tests live inside `catalog.rs` because the "in use" cases insert entries with raw SQL, which needs the private connection.
