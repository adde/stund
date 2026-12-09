# 08 — GUI: timer bar and entry list

**Goal:** the Timer view works: start a timer, classify it while it runs, stop it, and see recent entries grouped by day with totals. Entries can be continued. This is the screen the app opens on and the one that sets the visual tone.

**Depends on:** 07.

## Layout

```
  Timer                                                          [+ Add entry]

  ┌──────────────────────────────────────────────────────────────────────────┐
  │  What are you working on?                              0:42:17    ( ■ )  │
  │  ──────────────────────────────────────────────────────────────────────  │
  │  # Ticket      ● Webshop · Acme AB ▾      Programmering ▾          ✕     │
  └──────────────────────────────────────────────────────────────────────────┘

  This week                                                           23:15

  Today                                                                3:05
    Did some work    PROJ-123    ● Webshop  Acme AB    Programmering    09:00–10:20    1:20
    Standup                      ● Webshop  Acme AB    Möte             08:45–09:00    0:15

  Yesterday                                                            7:30
    …

                              Load older entries
```

## Commands (`commands/timer.rs`)

| Command | Arguments | Core call |
|---------|-----------|-----------|
| `start_timer` | `meta: EntryMeta` | `start_timer(&meta, now)` |
| `stop_timer` | — | `stop_timer(now)` (exists from step 07) |
| `discard_timer` | — | `discard_timer()` |
| `update_running_meta` | `meta: EntryMeta` | `update_entry_meta(running id, &meta)`; `notFound` if nothing is running |
| `continue_entry` | `id: i64` | `continue_entry(id, now)` |

All return `()`. Add each to `types.ts` / `api` and to the mock.

`EntryMeta` on the wire: `{ projectId: number | null, activityId: number | null, ticket: string, description: string }`.

## Timer card

A single card (`--bg-surface`, radius 10, hairline border, no shadow) at the top of the view. Two rows:

**Row 1** — description input, elapsed time, start/stop button.
- The description input has no visible border or background: 15 px text, placeholder `What are you working on?`. It is the largest text target on the screen and has focus when the app opens.
- Elapsed time: 30 px, medium weight, tabular numbers. `--fg-faint` showing `0:00:00` while idle; `--fg` while running.
- Start/stop: a 40 px circular button. Idle: accent fill with a play icon, label `Start timer`. Running: `--danger` fill with a stop icon, label `Stop timer`. Same position and size in both states.

**Row 2** — ticket input, project picker, activity picker, discard button; separated from row 1 by a hairline.
- Ticket: compact borderless input with a `#` icon, placeholder `Ticket`, about 120 px.
- Project picker and activity picker as ghost-style triggers (they gain a background on hover).
- Discard (`✕` icon button, label `Discard timer`) only while running, at the far right.

### Idle behaviour

- The four fields edit a local `draft` (`EntryMeta`), kept in the view's state so switching views does not lose it.
- The activity starts as the default activity (`snapshot.defaultActivityId`).
- `Start`, or Enter in the description or ticket field, calls `start_timer(draft)` through `mutate`, then resets the draft to empty with the default activity.
- Starting with everything empty is allowed.

### Running behaviour

- The fields show the running entry's values from a local edit buffer.
- **Syncing:** when a new snapshot arrives, overwrite the buffer from `snapshot.running` unless one of the two text inputs has focus (so the one-second refresh from an external change cannot clobber typing). When the running entry's id changes, always overwrite.
- **Committing:** text inputs commit on blur or Enter when the value differs from the snapshot; pickers commit immediately. Commit = `update_running_meta(buffer)` through `mutate`.
- After a commit the snapshot carries the normalised values from the core — typing `PROJ-1 | Fix login` and leaving the field moves `PROJ-1` into the ticket field.
- Elapsed: `formatHms(runningElapsed)`.
- While running, the card's left edge shows a 3 px `--running` bar, and the elapsed digits are the only thing that changes each second — nothing else in the view re-renders or shifts.
- Stop → `stop_timer`. Discard → `ConfirmDialog` (`Discard this timer?` / `Discard`, danger) → `discard_timer`.

### Stale timer banner

When the running entry is older than 10 hours, show a quiet banner between the card and the list:
`This timer has been running for 14:23.` `[Stop now]` `[Dismiss]`
`Dismiss` hides it until the running entry's id changes. Step 09 adds an `Edit…` button.

## Project picker (`components/ProjectPicker.svelte`)

Props: `tree`, `value: number | null`, `current: ProjectRef | null`, `onchange`.

- **Trigger:** `ColorDot` + project name, then the client name in `--fg-muted`. Without a selection: `Project` in muted text with a folder icon. `current` labels the trigger when the selected project is archived and therefore not in `tree`.
- **Panel** (`Popover`, 300 px wide, at most 340 px tall):
  1. Search input, focused on open, placeholder `Find project or client`.
  2. `No project` row.
  3. For each client: its name as an 11 px uppercase muted header (not selectable), then its projects as rows with colour dots. The current selection has a checkmark.
- **Filtering:** case-insensitive substring match of the query against `"<client> <project>"`; clients without a matching project are hidden. `No matches` when nothing is left.
- **Keyboard:** arrow keys move a highlighted row (skipping headers), Enter selects it, Escape closes and returns focus to the trigger. Typing always goes to the search input. Implement as a combobox (`role="combobox"` on the input, `role="listbox"` / `option` on the rows, `aria-activedescendant` for the highlight).
- **Empty tree:** `No projects yet` and a button `Go to Projects` that switches the view.

Put the filter in a pure function `filterTree(tree, query)` in `lib/` with tests.

## Activity picker (`components/ActivityPicker.svelte`)

The base `Select` (native menu) with `No activity` followed by the activities in name order. If the selected activity is archived, include it as an extra option so it still displays.

## Entry list

Source: `snapshot.days`, `snapshot.running`, `snapshot.weekFinishedSeconds`.

- **Week row:** `This week` in muted text and the total on the right: `formatHm(weekFinishedSeconds + (running.date >= weekStart ? runningElapsed : 0))`.
- **Day section:** header with `dayLabel(date, today)` (13 px semibold) and the day total on the right (`formatHm(finishedSeconds + elapsed of the running entry if its date matches)`). 20 px gap between sections. No card around a section; rows are separated from the header by spacing only.
- **Row** (36 px, radius 8, `--bg-hover` on hover and focus-within), columns on a fixed grid so they align across all days:

  | Column | Width | Content |
  |--------|-------|---------|
  | Description | flexible | text, or `No description` in `--fg-faint`; truncated with `title` |
  | Ticket | 96 | muted text, may be empty |
  | Project | 200 | `ColorDot` + project name, client name muted; or a warning `Pill` reading `No project` |
  | Activity | 120 | muted text |
  | Time range | 104 | `timeRange(row)`, muted, tabular |
  | Duration | 52 | `formatHm(seconds)`, right-aligned, tabular, primary text |
  | Actions | 84 | three `IconButton`s, see below |

- **Row actions:** continue (play icon, `Continue`), edit (pencil, `Edit`), delete (trash, `Delete`). Invisible until the row is hovered or contains focus (use opacity, not `display`, so they stay in the tab order and the layout does not shift). Continue calls `continue_entry(id)`. Edit and delete are rendered now and wired in step 09; until then they are disabled.
- A day whose only entry is the running one shows its header and total with no rows.
- **Empty state** (no days at all): `EmptyState` with a clock icon — `No time tracked yet` / `Start the timer or add an entry.`
- **Load older entries:** a ghost button under the list; moves `app.historyFrom` back 28 days and refreshes. Hide it when the last load returned no additional days twice in a row.
- The list scrolls inside the content area; the timer card stays fixed at the top of the view.
- At the minimum window width, hide the Activity column first, then Ticket (CSS container queries), rather than squeezing everything.

The toolbar's `[+ Add entry]` button is shown now and wired in step 09.

## Tests

Rust
- Each command implementation against an in-memory database: `start_timer` while one runs stops the first; `update_running_meta` with nothing running is `notFound`; `continue_entry` copies the meta.
- `update_running_meta` with `"PROJ-1 | Fix login"` as description yields a snapshot whose running entry has ticket `PROJ-1` and description `Fix login`.

Frontend
- `filterTree`: empty query returns everything; matching is case-insensitive and handles `å ä ö`; a query matching only a client name returns all its projects; no match returns an empty list.
- Day total and week total helpers: with and without a running entry, running entry dated before `weekStart`.
- The edit-buffer sync rule as a pure function: `(buffer, snapshotRunning, focused, previousId) → buffer`.

## Manual checks

Browser mode first (layout and interaction), then the real app with `STUND_DB=/tmp/stund-dev.sqlite3 pnpm tauri dev`.

1. The view matches the layout above in light and dark; columns line up across days; nothing shifts while the clock ticks.
2. Type a description, press Enter → the timer starts, the button turns into stop, the sidebar mini timer appears.
3. Type `PROJ-1 | Fix login`, press Tab → ticket shows `PROJ-1`, description `Fix login`.
4. Open the project picker with the keyboard only, type part of a client name, arrow down, Enter → selected; focus returns to the trigger.
5. Quit the app while the timer runs, relaunch → still running with the correct elapsed time.
6. Stop → the entry appears under Today; day and week totals include it.
7. Hover a row → actions fade in; `Continue` starts a new timer with the same fields.
8. With the app open, run `stund start test` in a terminal (step 06) → within about a second the card shows the new timer, without disturbing a text field being typed in.
9. Seed 30 days of entries → the last 14 days show; `Load older entries` reveals more.
10. Narrow the window to its minimum → columns drop out in the stated order; no horizontal scrolling.

## Acceptance criteria

- [ ] All ten manual checks pass (8 only if step 06 is built).
- [x] Listed tests pass; `make check` passes.
- [ ] The project picker is fully usable by keyboard and announces its options to a screen reader (check with VoiceOver on the Mac).
- [x] No rule from the core is re-implemented in the frontend.

## Out of scope

Editing and deleting entries (09), catalog screens (10), export (11), idle detection, drag-and-drop.

## Build notes

Built 2026-12-09 on Linux; looked at in headless Chromium against the mock, light and dark.

### Checked on a Mac (2026-12-09)

Checked in the real window on macOS 26.6 (Apple silicon), driven from inside the app: a temporary test hook ran scripts in the app's own webview against the real backend and took pictures of it. The hook was never committed.

- Check 1, 2, 6 and 10 again with the real backend and San Francisco, light and dark.
- Check 3: `PROJ-1 | Fix login` + Enter starts the timer with ticket `PROJ-1` and description `Fix login`. While idle the text is only a draft, so the split shows once the timer has started; on a running timer it shows when the field is left.
- Check 4: the project picker by keyboard: open, type `acm`, arrow down, Enter; the focus returns to the trigger.
- Check 5: the app was quit with a timer running and started again; the card showed the same elapsed time as `stund status`.
- Check 8: a timer started and stopped from the CLI appears in the card within about a second.
- Check 9: with 30 days of entries the last 14 days show, `Load older entries` reveals the rest, and the button then goes away.

### Fixed on the Mac

- **An untouched draft follows a new default activity.** After `Make default` on another activity, the idle card still preselected the old default until a timer had been started (step 10, manual check 7). `followDefault` in `timerBuffer.ts` moves a draft that still has the old default; a draft where another activity was picked is left alone. Tested.

### Still needs a person at the Mac

- VoiceOver on the project picker (the second acceptance criterion).
- Check 7, `Continue` on a row: tried against the mock only. The command has Rust tests.

### Deviations

- **Column widths of the entry list.** The widths in the table above add up to 728 px with gaps, but the content area is 776 px at the default window size and 880 px at most, which would leave 50–150 px for the description. Used instead: ticket 80, project 168, activity 104, time range 100, duration 44, actions 72 (three compact icon buttons), gaps 10. All columns are visible at the default window size with about 150 px of description; Activity is hidden below a list width of 760 px and Ticket below 640 px. At the minimum window size the description still has about 130 px.
- **"Load older entries" is shown exactly when there are older entries.** The snapshot has a new field `hasOlder`, from a new core function `Db::has_entries_before(t)`. This replaces the rule "hide after two loads that found nothing", which would have left a pointless button on a new database and no way to reach old entries after a long break. When the visible period is empty but older entries exist, the empty state says `Nothing since <date>` instead of `No time tracked yet`.
- **No focus ring on the two borderless inputs of the card.** A 3 px ring around the large description field dominated the screen when the app opened. The field gets a faint tint while focused and the caret shows the position.
- **After the card saves a change it always takes the saved values back**, also when the field still has the focus (Enter). That is what makes `PROJ-1 | Fix login` + Enter show the split at once.
- **A failed save of the running entry** (for example a description that is too long) shows the core's message as a toast and the field goes back to the saved text.
- **The default activity is preselected only when it is not archived**, the same choice as in the CLI.
- **Row actions** use the compact icon button (24 px). Edit and Delete are disabled until step 09, as is `Add entry`.
- **The mock** sorts names like the core (plain lowercase order, `Å` last) and has three entries older than two weeks so that loading older entries can be tried.
- `--fg-faint` was darkened in light mode and lightened in dark mode (`#86868B` / `#7C7C80`) so placeholders and the idle clock reach 3 : 1; the contrast test covers it.
- Pure helpers and their tests: `tree.ts` (`filterTree`), `totals.ts` (`dayTotal`, `weekTotal`), `timerBuffer.ts` (`syncBuffer`), `dates.ts` (`shiftDate`). The Timer view's state is in `state/timer.svelte.ts`.

