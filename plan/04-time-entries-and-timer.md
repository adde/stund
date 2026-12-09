# 04 — Time entries and the live timer

**Goal:** the core API for everything that happens to a time entry: starting and stopping the timer, adding entries by hand, editing, deleting, listing by day, plus the parsing and formatting helpers for times and durations.

**Depends on:** 03.

## Concepts

- An **entry** has a start, an optional end, and four classification fields: project, activity, ticket, description.
- The **running entry** is the one with no end. The database guarantees there is at most one (unique partial index from step 02).
- **The timer is not a process.** Starting writes a row with `start = now`; stopping writes `end = now`; elapsed time is always computed as `now − start`. Quitting the app, crashing, or rebooting does not stop the timer.
- An entry **belongs to the local calendar date of its start**. An entry from 23:30 to 00:30 counts entirely to the first day. Entries are never split at midnight.
- Entries may overlap. Nothing checks for it.

## Model additions (`model.rs`)

All structs here follow the serialisation convention from step 01: camelCase keys, and `start` / `end` as unix seconds (`end` is `null` while running).

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeEntry {
    pub id: i64,
    pub project_id: Option<i64>,
    pub activity_id: Option<i64>,
    pub ticket: String,
    pub description: String,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
}

impl TimeEntry {
    pub fn is_running(&self) -> bool;
    /// `end − start`, or `now − start` while running. Never negative.
    pub fn duration_seconds(&self, now: DateTime<Utc>) -> i64;
}

/// The user-editable classification of an entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryMeta {
    pub project_id: Option<i64>,
    pub activity_id: Option<i64>,
    pub ticket: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRef  { pub id: i64, pub name: String, pub color: String,
                         pub client_id: i64, pub client_name: String }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityRef { pub id: i64, pub name: String }

/// An entry joined with the names needed to display or export it.
/// Archived projects, clients and activities are included like any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDetails {
    pub entry: TimeEntry,
    pub project: Option<ProjectRef>,
    pub activity: Option<ActivityRef>,
}
```

## Rules

### Normalising `EntryMeta` (applied by every function that writes it)

1. `description`: replace every newline, carriage return and tab with a space, then trim. Longer than 500 characters → `Validation("Description cannot be longer than 500 characters.")`.
2. `ticket`: trim and collapse internal whitespace. Longer than 50 characters → `Validation("Ticket number cannot be longer than 50 characters.")`.
3. **Pipe shorthand** (ttsync convention): if `ticket` is empty and `description` contains `" | "` (space, pipe, space), split at the **first** occurrence. If the left part is non-empty and at most 50 characters, it becomes the ticket and the right part (trimmed) becomes the description. Otherwise leave both untouched.
   `"PROJ-123 | Did some work"` → ticket `PROJ-123`, description `Did some work`.
4. `project_id` / `activity_id`, when `Some`, must exist → otherwise `NotFound`. Archived targets are accepted (old entries keep pointing at archived items).

Expose this as `pub fn normalize_meta(&self, meta: &EntryMeta) -> Result<EntryMeta>` on `Db` so the GUI can preview the result.

### Times

- All instants are truncated to whole seconds before being stored.
- A finished entry needs `end > start` when created or edited by hand → otherwise `Validation("End must be after start.")`.
- `stop_timer` stores `end = max(now, start)`, so a zero-length entry is possible only through the timer.
- A running entry's start may be edited but must not be later than `now` → `Validation("A running timer cannot start in the future.")`.
- A finished entry cannot be turned back into a running one, and a running one cannot be given an end through `update_entry` (use `stop_timer`) → `Validation`.
- There is **no maximum duration** in the core. The dialog in step 09 warns above 16 hours but lets the user save.

## API

### Timer (`stund-core/src/timer.rs`)

```rust
impl Db {
    pub fn running_entry(&self) -> Result<Option<EntryDetails>>;

    /// Stops the running entry (if any) at `now`, then inserts a new running
    /// entry starting at `now`. One transaction.
    pub fn start_timer(&mut self, meta: &EntryMeta, now: DateTime<Utc>) -> Result<TimeEntry>;

    /// Returns the stopped entry, or `None` if nothing was running.
    pub fn stop_timer(&mut self, now: DateTime<Utc>) -> Result<Option<TimeEntry>>;

    /// Deletes the running entry. Returns whether there was one.
    pub fn discard_timer(&mut self) -> Result<bool>;

    /// `start_timer` with the meta copied from an existing entry.
    pub fn continue_entry(&mut self, id: i64, now: DateTime<Utc>) -> Result<TimeEntry>;
}
```

### Entries (`stund-core/src/entries.rs`)

```rust
impl Db {
    /// Manual entry.
    pub fn create_entry(&self, meta: &EntryMeta,
                        start: DateTime<Utc>, end: DateTime<Utc>) -> Result<TimeEntry>;

    /// Changes classification only. Works on running and finished entries.
    pub fn update_entry_meta(&self, id: i64, meta: &EntryMeta) -> Result<TimeEntry>;

    /// Changes everything. `end` must be `None` for the running entry and
    /// `Some` for a finished one (see rules).
    pub fn update_entry(&mut self, id: i64, meta: &EntryMeta,
                        start: DateTime<Utc>, end: Option<DateTime<Utc>>,
                        now: DateTime<Utc>) -> Result<TimeEntry>;

    pub fn delete_entry(&self, id: i64) -> Result<()>;
    pub fn get_entry(&self, id: i64) -> Result<EntryDetails>;

    /// Entries with `from <= start < to`, newest start first (ties: higher id first).
    /// Includes the running entry if its start is in range.
    pub fn list_entries(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<EntryDetails>>;

    /// Entries whose local start date is within `first..=last`.
    pub fn list_entries_for_dates<Tz: TimeZone>(&self, first: NaiveDate, last: NaiveDate,
                                                 tz: &Tz) -> Result<Vec<EntryDetails>>;
}
```

Every write sets `updated_at` (and `created_at` on insert) with SQL `strftime('%s','now')`; like in step 03 this is bookkeeping that no logic reads.

`EntryDetails` is produced by one `SELECT … FROM time_entries e LEFT JOIN projects p … LEFT JOIN clients c … LEFT JOIN activities a …` with a shared row-mapping function. Do not issue a query per entry.

### Grouping (`entries.rs`)

```rust
pub struct DayGroup<'a> {
    pub date: NaiveDate,
    pub total_seconds: i64,              // running entry counted up to `now`
    pub entries: Vec<&'a EntryDetails>,  // same order as the input
}

/// Groups by local start date. Expects input sorted newest first and returns
/// days newest first.
pub fn group_by_day<'a, Tz: TimeZone>(entries: &'a [EntryDetails], tz: &Tz,
                                       now: DateTime<Utc>) -> Vec<DayGroup<'a>>;

/// Sum of durations of entries whose local start date is in `first..=last`.
pub fn total_seconds<Tz: TimeZone>(entries: &[EntryDetails], first: NaiveDate,
                                    last: NaiveDate, tz: &Tz, now: DateTime<Utc>) -> i64;
```

## Time helpers (`stund-core/src/timeutil.rs`)

All pure functions. All error cases return `Error::Validation` with a message that can be shown next to the input field.

```rust
/// Local calendar date of an instant.
pub fn local_date<Tz: TimeZone>(t: DateTime<Utc>, tz: &Tz) -> NaiveDate;

/// First instant of a local date. If local midnight does not exist (DST gap),
/// use the first instant after it that does; if it is ambiguous, the earlier one.
pub fn start_of_day_utc<Tz: TimeZone>(date: NaiveDate, tz: &Tz) -> DateTime<Utc>;

/// Local date + time of day → instant. Ambiguous (autumn DST) → the earlier one.
/// Non-existent (spring DST gap) → Validation("02:30 does not exist on 2027-03-28 (daylight saving time).")
pub fn local_to_utc<Tz: TimeZone>(date: NaiveDate, time: NaiveTime, tz: &Tz) -> Result<DateTime<Utc>>;

/// Start and end for a manual entry given one date and two times of day.
/// end > start  → same day.   end < start → end is on the next day.
/// end == start → Validation("Start and end are the same.")
pub fn resolve_manual_times<Tz: TimeZone>(date: NaiveDate, start: NaiveTime, end: NaiveTime,
                                          tz: &Tz) -> Result<(DateTime<Utc>, DateTime<Utc>)>;

/// Monday of the week containing `date`.
pub fn week_start(date: NaiveDate) -> NaiveDate;

pub fn parse_time_of_day(input: &str) -> Result<NaiveTime>;
pub fn parse_duration(input: &str) -> Result<i64>;       // seconds, > 0
pub fn format_hms(seconds: i64) -> String;               // "1:05:09", "0:00:07", "12:00:00"
pub fn format_hm(seconds: i64) -> String;                // "1:05", "0:00" (seconds truncated)
```

### `parse_time_of_day`

Trim the input. `.` is accepted as a separator in place of `:`.

| Form | Meaning | Examples |
|------|---------|----------|
| 1–2 digits | hour, minute 0 | `9` → 09:00, `09` → 09:00, `0` → 00:00, `17` → 17:00 |
| 3–4 digits | `HMM` / `HHMM` | `930` → 09:30, `0930` → 09:30, `1745` → 17:45 |
| `H:MM`, `HH:MM`, with `:` or `.` | as written | `9:30`, `09:30`, `9.30` → 09:30 |

Hour must be 0–23 and minute 0–59. Everything else is an error: `24`, `9:60`, `12345`, `9:3`, `abc`, empty.
Message: `Could not read "25:00" as a time. Try 9, 930 or 09:30.`

### `parse_duration`

Trim, lower-case, replace `,` with `.` (Swedish decimal comma).

| Form | Meaning | Examples |
|------|---------|----------|
| `H:MM` or `H:MM:SS` | clock style; MM and SS are 0–59 | `1:30` → 5400, `0:45` → 2700, `1:30:15` → 5415 |
| number + units, any of `h`, `m`/`min`, `s`, in that order, spaces optional, at least one | hours may be decimal | `90m` → 5400, `1h30m` → 5400, `1h 30m` → 5400, `45 min` → 2700, `0.25h` → 900 |
| plain number | **hours** | `2` → 7200, `1.5` → 5400, `1,5` → 5400 |

Round to whole seconds. Zero, negative, empty or unparseable input is an error: `0`, `-1`, `1:75`, `abc`, `1h30` (missing unit on the second part).
Messages: `Duration must be greater than zero.` and `Could not read "abc" as a duration. Try 1:30, 1.5 or 1h 30m.`

## Tests

Add `chrono-tz` as a **dev-dependency** of `stund-core` for the DST cases. Use `FixedOffset::east_opt(3600)` (UTC+1) everywhere else. Build instants with a helper like `utc("2026-12-08 09:00:00")`.

Meta
- Newlines and tabs in a description become spaces; surrounding whitespace is trimmed.
- Pipe shorthand: `"PROJ-123 | Did some work"` splits; `"A | B | C"` gives ticket `A`, description `B | C`; an explicit ticket prevents splitting; a left part longer than 50 characters prevents splitting; `"a|b"` (no spaces) is not split.
- 501-character description and 51-character ticket are rejected.
- Unknown `project_id` → `NotFound`; an archived project is accepted.

Timer
- `start_timer` on an empty database creates a running entry; `running_entry()` returns it with joined names.
- `start_timer` while one is running: the old entry ends at exactly `now`, the new one starts at `now`, and exactly one row has no end.
- `stop_timer` with nothing running returns `None` and changes nothing.
- `stop_timer` with `now` earlier than `start` (clock moved back) stores `end == start`.
- `discard_timer` removes the row; returns `false` the second time.
- `continue_entry` copies all four meta fields and leaves the source entry untouched; unknown id → `NotFound`.
- The timer state survives reopening the database file (temp file, drop `Db`, open again).

Entries
- `create_entry` with `end <= start` is rejected.
- `update_entry` on the running entry with `end = Some(..)` is rejected; on a finished entry with `end = None` is rejected; running entry with `start > now` is rejected.
- `update_entry_meta` on the running entry keeps it running.
- `delete_entry` on an unknown id → `NotFound`.
- `list_entries` boundaries: an entry starting exactly at `from` is included, exactly at `to` is excluded; order is newest first.
- `list_entries_for_dates` with UTC+1: an entry starting at `2026-12-07T23:30:00Z` (00:30 local on the 8th) is returned for the 8th and not for the 7th.

Grouping
- Three entries over two local days produce two groups, newest day first, with correct totals.
- An entry from 23:30 to 00:30 local is in the first day's group with a total of 3600.
- A running entry contributes `now − start` to its day's total.

Serialisation
- An `EntryDetails` for a running entry serialises with `entry.start` as a number, `entry.end` as `null`, and keys `projectId`, `activityId`, `clientName` in camelCase; it deserialises back to an equal value.

Time helpers
- Every example in the two tables above, including every listed error.
- `format_hms(3909) == "1:05:09"`, `format_hms(7) == "0:00:07"`, `format_hms(360000) == "100:00:00"`; `format_hm(3909) == "1:05"`.
- `week_start`: Wednesday 2026-12-09 → 2026-12-07; Monday 2026-12-07 → itself; Sunday 2026-12-13 → 2026-12-07.
- `resolve_manual_times`: 09:00–10:30 is 5400 s on the same day; 23:00–01:00 is 7200 s ending on the next day; equal times are rejected.
- DST with `chrono_tz::Europe::Stockholm`: `local_to_utc(2027-03-28, 02:30)` is an error; `local_to_utc(2027-10-31, 02:30)` returns the earlier instant (`00:30:00Z`); a manual entry 01:00–04:00 on 2027-03-28 lasts 7200 s.

## Acceptance criteria

- [x] Every function in the API sections exists with the stated behaviour.
- [x] All listed tests pass, and none of them calls `Utc::now()` or uses `chrono::Local`.
- [x] `stund-core` contains no call to `Utc::now()` or `Local` outside tests and doc comments (`grep` to verify).
- [x] `make check` passes.

## Out of scope

Export rounding (step 05). Idle detection. Overlap warnings. Splitting entries at midnight.

## Build notes

- **Messages the plan left open** (all `Validation`):
  - `update_entry` on the running entry with an end: `A running timer has no end time. Stop the timer first.`
  - `update_entry` on a finished entry without an end: `A finished entry needs an end time. Start a new timer instead.`
  - `resolve_manual_times` when the date cannot be advanced: `The date is out of range.`
- **`list_entries_for_dates`** queries a range of instants that is 25 hours wider on each side and then keeps exactly the entries whose `local_date` is within the dates. The result is always consistent with `group_by_day` and the export, also on days when the clock is moved across midnight. With `first > last` it returns an empty list.
- **`start_of_day_utc` in a DST gap** finds the first existing instant with a binary search over seconds; tested with `America/Santiago`, where 2019-09-08 began at 01:00.
- **Parsing is strict where the plan's tables are:** minutes and seconds in `H:MM[:SS]` need two digits; only hours may be decimal (`1.5m` is rejected); a negative but otherwise readable duration gets `Duration must be greater than zero.` Hours are computed in integers, so `0.25h` is exactly 900.
- **Additions to the API:** `TimeEntry::meta()`, `timeutil::add_seconds(start, seconds)` (overflow-safe `start + duration`, used by the CLI; error `The duration is too long.`).
- **Write transactions use `BEGIN IMMEDIATE`** so that a second process waits for the lock instead of failing halfway.
- Tests are in `tests/entries.rs` and `tests/timer.rs` (public API only); the time helpers are tested inside `timeutil.rs`.
