# 11 — GUI: export

**Goal:** the `Export` view lets the user pick a date range, see exactly what will be written, fix what would be skipped, and save the ttsync-format CSV.

**Depends on:** 05 (format and core API), 07 (shell), 09 (the entry dialog, used for fixing skipped entries).

## Layout (`views/Export.svelte`)

```
  Export                                                            [ Export CSV… ]

  ( This week | Last week | This month | Last month | Custom )   [2026-12-07] – [2026-12-09]

  ┌─ ⚠ 2 entries will not be exported ─────────────────────────────────────────────┐
  │  Tue 8 Dec   15:00–15:45   Unsorted        No project                   Edit   │
  │  Tue 8 Dec   16:00–…       In progress     Timer is running                    │
  └────────────────────────────────────────────────────────────────────────────────┘

  Datum        Artikel  Tid (timmar)  Kund     Projekt   Aktivitet      Ärendenummer  Beskrivning         Tracked
  2026-12-08   Normal   0.5           Acme AB  Webshop   Möte                         Standup, planning      0:30
  2026-12-08   Normal   1.5           Acme AB  Webshop   Programmering  PROJ-123      Did some work          1:20
  2026-12-07   Normal   4             Acme AB  Intranät  Programmering                Said "hej"             4:00

  3 rows · 6 hours to report · 5:50 tracked
```

## Core addition (`stund-core/src/export.rs`)

```rust
pub enum ExportPreset { ThisWeek, LastWeek, ThisMonth, LastMonth }

/// Inclusive local dates.
pub fn preset_range(preset: ExportPreset, today: NaiveDate) -> (NaiveDate, NaiveDate);
```

| Preset | From | To |
|--------|------|----|
| This week | Monday of this week | today |
| Last week | Monday of last week | Sunday of last week |
| This month | 1st of this month | today |
| Last month | 1st of last month | last day of last month |

`ThisWeek` must equal `default_range(today)` from step 05.

## Commands (`commands/export.rs`)

| Command | Arguments | Returns |
|---------|-----------|---------|
| `export_presets` | — | `{ thisWeek, lastWeek, thisMonth, lastMonth }`, each `{ from, to }` as dates, computed for today |
| `export_preview` | `from`, `to` | `ExportPreview` |
| `export_default_path` | — | `String` — full path suggestion |
| `export_csv` | `from`, `to`, `path` | `ExportResult` |

```rust
pub struct ExportPreview {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub header: [String; 8],             // CSV_HEADER
    pub rows: Vec<PreviewRow>,
    pub skipped: Vec<SkippedRow>,
    pub total_hours_text: String,        // format_half_hours(total), e.g. "41.5"
    pub total_seconds: i64,
}
pub struct PreviewRow {
    pub entry_id: i64,
    pub fields: [String; 8],             // ExportRow::fields() — exactly what is written
    pub seconds: i64,                    // actual tracked time
}
pub struct SkippedRow {
    pub entry: EntryRow,                 // the DTO from step 07
    pub reason: SkipReason,              // "noProject" | "running"
}
pub struct ExportResult {
    pub path: String,
    pub row_count: usize,
    pub total_hours_text: String,
}
```

Behaviour:

- `export_preview` → `build_export(from, to, &Local)`. `from > to` surfaces the core's `validation` error.
- `export_default_path` → `<dir>/time-entries.csv`, where `<dir>` is the first that exists of: the `last_export_dir` setting, the user's Downloads folder, the home directory. Use Tauri's path resolver for the latter two.
- `export_csv`:
  1. A path without an extension gets `.csv` appended.
  2. A parent directory that does not exist → `validation`: `That folder does not exist.` Directories are not created.
  3. Build the report again from the database and write it with `write_csv_file` (step 05). An existing file is replaced; the save dialog has already asked the user.
  4. Store the parent directory in the `last_export_dir` setting.
  5. I/O failures → `validation` kind with `Could not write the file: <reason>` (the user can act on it by choosing another place).

Rebuilding in step 3 means the file reflects the database at the moment of export. Because the view refreshes its preview on every data change, that is also what the user is looking at.

## Period

- A `SegmentedControl` with the four presets and `Custom`, followed by two `DateField`s.
- On opening the view for the first time: fetch `export_presets`, select `This week`.
- Selecting a preset fills both date fields. Changing a date field by hand switches the control to `Custom`.
- When the dates change, call `export_preview`. If it returns a `validation` error (`from` after `to`), show the message beside the date fields and disable `Export CSV…`.
- Refresh `export_presets` on the `day-changed` event.
- The view's state (preset, dates) lives in a module-level state object so that switching views does not reset it.

## Skipped entries

Shown only when `skipped` is non-empty: a card tinted with the warning colour at low opacity, hairline border in the warning colour.

- Heading with a warning icon: `2 entries will not be exported` (singular: `1 entry will not be exported`).
- One row per entry: `dayLabel`, `timeRange`, description (or `No description`), and the reason:

  | `reason` | Text | Action |
  |----------|------|--------|
  | `noProject` | `No project` | `Edit` (ghost button) → opens the entry dialog from step 09 |
  | `running` | `Timer is running` | none |

- After the dialog saves, the refresh rebuilds the preview and the entry moves from the warning into the table.
- With more than five skipped entries, show five and a `Show all` toggle.

## Preview table

- A real `<table>` with the eight CSV headers exactly as exported, plus a ninth column `Tracked` (right-aligned, muted, `formatHm(seconds)`, header tooltip `Actual time. Not part of the file.`).
- Cells show `fields[i]` verbatim — the frontend formats nothing in the first eight columns.
- Header row: 11 px uppercase muted text on `--bg-subtle`, sticky while the table scrolls. Rows 32 px, hairline separators, tabular numbers in the date and hours columns. `Beskrivning` is the flexible column; long text truncates with a `title`.
- Text in this table is selectable (an exception to the global rule), so a value can be copied.
- Summary line under the table: `3 rows · 6 hours to report · 5:50 tracked`, built from `rows.length`, `totalHoursText` and `formatHm(totalSeconds)`.
- No rows: `EmptyState` — `Nothing to export in this period`. `Export CSV…` stays enabled and writes a header-only file, as ttsync would.

## Exporting

`Export CSV…` (primary button in the toolbar; also `Cmd+E` while the view is open):

1. Open the native save dialog through `@tauri-apps/plugin-dialog`'s `save()`, with `defaultPath` from `export_default_path` and a filter `CSV` / `csv`.
2. Cancelled (returns `null`) → nothing happens.
3. Otherwise call `export_csv(from, to, path)`.
4. Success → toast `Exported 23 rows (41.5 hours)` with an action `Show in Finder`, which calls the opener plugin's reveal function on the path. Label the action `Show in folder` when not on macOS.
5. `validation` error → error toast with the message.

In browser mode the mock skips the dialog and reports a fake success.

## Tests

Rust
- `preset_range` for a mid-week day, a Monday, a Sunday, the 1st of a month, and a day in January (last month is December of the previous year; last week may cross a year boundary). `ThisWeek` equals `default_range`.
- `export_preview` implementation with the golden fixture from step 05: `rows[..].fields` equal the lines of the golden file split on commas (for the rows without quoted fields) and `total_hours_text == "7"`, two skipped entries with the right reasons.
- `export_csv` implementation into a temp directory: the file equals the golden bytes; `last_export_dir` is stored; a missing extension is appended; a non-existent parent directory yields `validation` and writes nothing.
- Default path fallback order as a pure function taking the three candidate directories.
- JSON shape of `ExportPreview`, `PreviewRow`, `SkippedRow`, `ExportResult`.

Frontend
- Summary line text for 0, 1 and many rows (`1 row`, not `1 rows`).
- Skipped heading singular and plural.
- Preset → `Custom` switching rule as a pure function.

## Manual checks

1. With a few entries this week, open `Export` → the table lists them newest first, hours rounded up to half hours, `Tracked` showing the real time.
2. An entry without a project appears in the warning card; `Edit`, assign a project, save → it moves into the table.
3. A running timer appears in the warning card as `Timer is running`.
4. Switch presets → dates and table follow. Change a date → the control shows `Custom`.
5. `Export CSV…` opens the native save sheet with `time-entries.csv` preselected in Downloads; saving writes the file; `Show in Finder` reveals it.
6. Open the file in a text editor: header and rows match the table; `å ä ö` are intact; no blank lines; one trailing newline.
7. **Import the file into Tidig** (the user does this) — clients, projects, activities, ticket numbers, descriptions and hours land in the right fields without manual adjustment. This is the real acceptance test for the format; record the outcome in the build notes.
8. Export again → the dialog opens in the folder used last time, also after restarting the app.
9. The view looks right in light and dark; the table header stays in place while scrolling; at minimum width the table scrolls horizontally inside its own area and nothing else does.

## Acceptance criteria

- [ ] Manual checks 1–6, 8 and 9 pass; check 7 is confirmed by the user or explicitly noted as pending.
- [x] The frontend contains no rounding, date arithmetic or CSV formatting — every exported string comes from `stund-core`.
- [x] Listed tests pass; `make check` passes.

## Out of scope

Other formats, choosing columns, per-client files, e-mailing or uploading the file, remembering custom ranges.

## Build notes

Built 2026-12-09 on Linux; the view was exercised in headless Chromium against the mock, light and dark: presets and dates, the warning card, fixing an entry without a project from it (it moves into the table), an invalid period, the empty period, `Ctrl+E`, and the toast.

### Checked on a Mac (2026-12-09)

Checked in the real window on macOS 26.6 (Apple silicon), driven from inside the app: a temporary test hook ran scripts in the app's own webview against the real backend and took pictures of it. The hook was never committed.

- Check 1 to 4 with real data: rows newest first, hours rounded up, the warning card with the running timer and an entry without a project, fixing that entry from the card (it moves into the table), presets, and `Custom` after changing a date.
- Check 6: the file written by `export_csv` from the app: header and rows match the table, `å ä ö` intact, UTF-8 without a byte-order mark, one trailing newline.
- Check 8, backend side: after an export the suggested path is in the folder used last, also after restarting the app.
- Check 9: light and dark; at the minimum window size only the table scrolls sideways.
- **Column widths.** With San Francisco the table was 8 px too wide at the default window size with short names. The cell padding went from 8 to 6 px a side, which makes it fit. With longer client and project names it is still wider than the window and scrolls inside its own area, as specified.

### Still needs a person at the Mac

- Check 5 and the visible half of check 8: the native save sheet attached to the window, with `time-entries.csv` preselected, and `Show in Finder` on the toast. The session that did the checks could not see or operate a native dialog.
- **Manual check 7 — importing a file into Tidig — is pending.** It is the real acceptance test of the format and only the user can do it.

### Deviations

- **The save dialog and "reveal" go through the API layer** as `chooseExportPath(defaultPath)` and `revealFile(path)`, so the view imports nothing from Tauri. `lib/api/tauri.ts` remains the only file that does. The mock returns the suggested path and reports success.
- **The preview reloads whenever the snapshot changes**, which covers every change made in the app and every `data-changed` event. An answer that arrives for dates that have since changed is dropped.
- **Changing a date by hand** switches the control to `Custom` only if the dates no longer equal the selected preset's (`periodAfterDateChange`). It never jumps to a different preset that happens to match.
- **The presets are refetched when `snapshot.today` changes**, which happens on the `day-changed` event; a selected preset then moves to the new dates.
- **The table is as tall as its rows** and scrolls inside its own area, in both directions, once the window is too small. The view uses `View` with `scroll={false}` for this, a new option.
- **Headers are shown in capitals by CSS**; the text itself is the header exactly as exported, so copying gives the real names.
- **`Show all` becomes `Show fewer`** once expanded.
- **`export_csv`:** a path ending in a dot gets `csv` appended (`week.` → `week.csv`); a bare file name is written to the current folder and no folder is remembered; a target that cannot be written (for example an existing folder of that name) gives `Could not write the file: …`.
- **`export_default_path`** gives just `time-entries.csv` when none of the three folders exists.
- **`ExportPreset`** (core) serialises as `thisWeek` … `lastMonth`; `export_presets` returns the four ranges as `{ from, to }`.
- Wording helpers with tests are in `lib/exportText.ts`: `summaryLine`, `skippedHeading`, `exportedMessage` (all with singular forms, also `1 hour`) and `periodAfterDateChange`.

