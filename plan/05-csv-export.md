# 05 — CSV export (ttsync format)

**Goal:** the core can turn the entries of a date range into a CSV file that is byte-compatible with what [adde/ttsync](https://github.com/adde/ttsync) writes, so it imports into Tidig unchanged.

**Depends on:** 04.

This file is the reference for the format. It was derived from reading `src/main.go` of ttsync v1.3.1 (the `createCsv`, `getDate`, `getDuration`, `getActivity`, `getTicketNumber` and `getDescription` functions) and from the behaviour of Go's `encoding/csv` writer, which ttsync uses with default settings.

## The format

### File level

| Property | Value |
|----------|-------|
| Encoding | UTF-8, **no** byte-order mark |
| Delimiter | `,` |
| Line ending | `\n` (LF) after every record, including the last |
| Header | always present, always the first line |
| Rows | one per time entry, no aggregation |

### Header (exact bytes)

```
Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning
```

### Columns

| # | Header | Content | Rule |
|---|--------|---------|------|
| 1 | `Datum` | Date of the entry | Local calendar date of the entry's **start**, `YYYY-MM-DD` |
| 2 | `Artikel` | Article | Always the literal `Normal` |
| 3 | `Tid (timmar)` | Hours | Duration rounded **up** to the next half hour, see below |
| 4 | `Kund` | Client name | As stored |
| 5 | `Projekt` | Project name | As stored |
| 6 | `Aktivitet` | Activity name | The entry's activity; if it has none, the default activity's name; if no default is set, the literal `Programmering` |
| 7 | `Ärendenummer` | Ticket number | The entry's ticket, may be empty |
| 8 | `Beskrivning` | Description | The entry's description, may be empty |

### Hours

ttsync computes `ceil(seconds / 3600 × 2) / 2` and prints it without decimals when whole, otherwise with one decimal and a `.` as decimal separator. Each entry is rounded on its own.

Implement it in integers:

```rust
/// Number of half hours, rounded up. Precondition: seconds >= 0.
pub fn round_up_half_hours(seconds: i64) -> i64 { (seconds + 1799) / 1800 }

/// 3 → "1.5", 4 → "2", 0 → "0"
pub fn format_half_hours(half_hours: i64) -> String
```

| Seconds | Half hours | Text |
|---------|-----------|------|
| 0 | 0 | `0` |
| 1 | 1 | `0.5` |
| 1799 | 1 | `0.5` |
| 1800 | 1 | `0.5` |
| 1801 | 2 | `1` |
| 3600 | 2 | `1` |
| 3601 | 3 | `1.5` |
| 5400 | 3 | `1.5` |
| 27000 | 15 | `7.5` |
| 28800 | 16 | `8` |
| 36000 | 20 | `10` |

### Quoting (mirror of Go's `encoding/csv`)

A field is written inside double quotes **only if** one of these holds:

1. it contains `,`, `"`, `\r` or `\n`;
2. its first character is whitespace (`char::is_whitespace`);
3. it is exactly `\.` (backslash, dot).

An empty field is written as nothing (two adjacent commas). Inside a quoted field, `"` is written as `""`; everything else is written unchanged.

Write this by hand — it is about twenty lines. The `csv` crate is not used because its "quote when necessary" rule differs from Go's in case 2 and 3, and a hand-written writer keeps the output provably identical.

```rust
fn field_needs_quotes(field: &str) -> bool {
    if field.is_empty() { return false; }
    if field == "\\." { return true; }
    if field.contains([',', '"', '\r', '\n']) { return true; }
    field.chars().next().is_some_and(char::is_whitespace)
}
```

### Which entries are exported

| Entry | Exported? | ttsync behaviour this mirrors |
|-------|-----------|-------------------------------|
| Finished, has a project | Yes | — |
| Finished, **no project** | **No** — reported as skipped | ttsync writes a row only when the project has a client |
| Running | **No** — reported as skipped | ttsync has no sensible output for a running Toggl entry |
| Zero seconds long, has a project | Yes, with hours `0` | ttsync prints `0` |
| Project or client archived | Yes | archiving only affects pickers |

### Order

Newest start first (ties: higher id first). ttsync writes rows in the order the Toggl API returns them, which in practice is newest first.

### Date range

The caller gives two **inclusive local dates**. An entry is in range when the local date of its start is within them. Use `list_entries_for_dates` from step 04.

Default range (used by the CLI and the GUI): Monday of the current week through today. ttsync's default start is the same Monday.

### Known, deliberate differences from ttsync

| Topic | ttsync | This app |
|-------|--------|----------|
| Source of ticket and description | Splits the Toggl description on `" \| "` | Separate fields (the split happens at input time, step 04) |
| Date | Formats the timestamp in whatever offset the Toggl API returned | Local date of the start |
| Activity | First Toggl tag, else `Programmering` | The entry's activity, else the configurable default |

None of these change the file format.

## API (`stund-core/src/export.rs`)

The data structs and `SkipReason` follow the serialisation convention from step 01 (`SkipReason` serialises as `"noProject"` / `"running"`).

```rust
pub const CSV_HEADER: [&str; 8] = ["Datum", "Artikel", "Tid (timmar)", "Kund", "Projekt",
                                   "Aktivitet", "Ärendenummer", "Beskrivning"];
pub const ARTICLE: &str = "Normal";
pub const FALLBACK_ACTIVITY: &str = "Programmering";
pub const DEFAULT_FILE_NAME: &str = "time-entries.csv";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRow {
    pub entry_id: i64,
    pub date: NaiveDate,
    pub seconds: i64,        // actual tracked time
    pub half_hours: i64,     // rounded
    pub client: String,
    pub project: String,
    pub activity: String,
    pub ticket: String,
    pub description: String,
}

impl ExportRow {
    /// The eight CSV fields in column order.
    pub fn fields(&self) -> [String; 8];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason { NoProject, Running }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedEntry { pub entry: EntryDetails, pub reason: SkipReason }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub first: NaiveDate,
    pub last: NaiveDate,
    pub rows: Vec<ExportRow>,
    pub skipped: Vec<SkippedEntry>,
}

impl ExportReport {
    pub fn total_seconds(&self) -> i64;      // sum over rows
    pub fn total_half_hours(&self) -> i64;   // sum over rows
}

/// Monday of the week containing `today`, through `today`.
pub fn default_range(today: NaiveDate) -> (NaiveDate, NaiveDate);

impl Db {
    /// `first > last` → Validation("The start date must not be after the end date.")
    pub fn build_export<Tz: TimeZone>(&self, first: NaiveDate, last: NaiveDate,
                                       tz: &Tz) -> Result<ExportReport>;
}

/// Header plus one line per row.
pub fn write_csv<W: std::io::Write>(rows: &[ExportRow], out: W) -> std::io::Result<()>;

/// Writes to `<path>.tmp` in the same directory, then renames over `path`.
/// An existing file is replaced (ttsync also overwrites).
pub fn write_csv_file(rows: &[ExportRow], path: &Path) -> Result<()>;
```

`build_export` does not need `now`: running entries are skipped, so every exported duration is `end − start`.

An empty range still produces a valid file containing only the header line.

## Tests

### Unit

- Every row of the rounding table.
- `field_needs_quotes` and the writer: empty field → nothing; `a,b` → `"a,b"`; `say "hi"` → `"say ""hi"""`; leading space ` x` → `" x"`; trailing space `x ` → unquoted; `\.` → `"\."`; `Ärende` → unquoted; a field with `\n` → quoted with the newline preserved.
- `default_range(2026-12-09)` (a Wednesday) → `(2026-12-07, 2026-12-09)`; on a Monday → that same day twice; on a Sunday → the Monday six days before, through the Sunday.
- `build_export` with `first > last` → `Validation`.

### Golden file

Fixture, time zone UTC+1 (`FixedOffset::east_opt(3600)`), default activity `Programmering`:

| Local start | Local end | Client / Project | Activity | Ticket | Description |
|-------------|-----------|------------------|----------|--------|-------------|
| 2026-12-08 09:00 | 10:20 | `Acme AB` / `Webshop` | Programmering | `PROJ-123` | `Did some work` |
| 2026-12-08 13:00 | 13:30 | `Acme AB` / `Webshop` | Möte | — | `Standup, planning` |
| 2026-12-07 08:00 | 12:00 | `Nordic "Fika" Co` / `Intranät` | *(none)* | — | `Said "hej"` |
| 2026-12-07 23:30 | 2026-12-08 00:30 | `Acme AB` / `Webshop` | Programmering | `OPS-9` | *(empty)* |
| 2026-12-08 15:00 | 15:45 | *(no project)* | Programmering | — | `Unsorted` |
| 2026-12-08 16:00 | *(running)* | `Acme AB` / `Webshop` | Programmering | — | `In progress` |
| 2026-12-06 10:00 | 11:00 | `Acme AB` / `Webshop` | Programmering | — | `Outside range` |

`build_export(2026-12-07, 2026-12-08)` followed by `write_csv` must produce **exactly** these bytes (each line ends with `\n`, including the last):

```
Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning
2026-12-08,Normal,0.5,Acme AB,Webshop,Möte,,"Standup, planning"
2026-12-08,Normal,1.5,Acme AB,Webshop,Programmering,PROJ-123,Did some work
2026-12-07,Normal,1,Acme AB,Webshop,Programmering,OPS-9,
2026-12-07,Normal,4,"Nordic ""Fika"" Co",Intranät,Programmering,,"Said ""hej"""
```

and the report must contain two skipped entries: `Unsorted` with `NoProject` and `In progress` with `Running`. `total_half_hours()` is 14 (7 hours); `total_seconds()` is 24600.

Store the expected text in `stund-core/tests/fixtures/export_golden.csv` and compare bytes. Make sure the fixture file itself has LF line endings and no BOM (add `*.csv -text` to `.gitattributes` so Git never converts it).

### Further integration cases

- Local-date boundary: an entry starting at `2026-12-07T23:30:00Z` is exported with date `2026-12-08` under UTC+1.
- With the default activity setting deleted, an entry without activity exports `Programmering`.
- With the default activity changed to `Möte`, an entry without activity exports `Möte`.
- An entry on an archived project of an archived client is exported.
- A zero-second entry (start the timer and stop at the same instant) exports hours `0`.
- An empty range writes only the header line.
- `write_csv_file` replaces an existing file and leaves no `.tmp` file behind.

## Acceptance criteria

- [x] The golden test passes byte for byte.
- [x] All other listed tests pass.
- [x] No dependency on the `csv` crate.
- [x] `make check` passes.

## Out of scope

Other export formats, other delimiters, a decimal comma, merging entries, configurable rounding, importing.

## Build notes

- The format was checked once more against `src/main.go` of ttsync (`createCsv`, `getDuration`, `getActivity`); it matches this file.
- **`export::csv_text(rows)`** was added: the whole file as a `String`. `write_csv` writes exactly that.
- **`write_csv_file`** removes the `.tmp` file again if writing or renaming fails.
- **An entry that is running and has no project** is reported as `Running`.
- The serialisation test for `ExportReport` and `SkipReason` is in `export.rs`; the golden file and the integration cases are in `tests/export.rs`. One more case was added: two ten-minute entries export as two half hours (each entry is rounded on its own).
