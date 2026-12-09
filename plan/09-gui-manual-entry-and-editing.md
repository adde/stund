# 09 — GUI: manual entries, editing, deleting

**Goal:** entries can be added after the fact, and any entry — including the running one — can be edited or deleted.

**Depends on:** 08.

The form's behaviour (linked start / end / duration, defaults, validation) is implemented **in the core** and reached through commands, so time parsing exists once and is tested in Rust. The frontend holds the text the user typed and displays what the backend returns.

## Entry points

| Trigger | Opens the dialog for | 
|---------|----------------------|
| `[+ Add entry]` in the toolbar, or `Cmd+N` | a new entry |
| Edit button on a row, or double-click on a row | that entry |
| Click on the elapsed time in the timer card while running | the running entry |
| `Edit…` in the stale-timer banner (add this button now) | the running entry |
| Delete button on a row | — (confirmation only) |

## Core addition: `stund-core/src/entry_form.rs`

```rust
pub enum TimeField { Start, End, Duration }        // which field the user just committed
pub enum LastEdited { End, Duration }

pub struct EntryForm {
    pub id: Option<i64>,                 // None = new entry
    pub running: bool,
    pub meta: EntryMeta,
    pub project: Option<ProjectRef>,     // for labelling an archived selection
    pub date: NaiveDate,
    pub start_text: String,
    pub end_text: String,                // "" while running
    pub duration_text: String,           // "" while running
    pub last_edited: LastEdited,
    /// Instants as stored, for entries being edited. Used to keep seconds
    /// when the user did not change a time.
    pub original_start: Option<DateTime<Utc>>,
    pub original_end: Option<DateTime<Utc>>,
}

pub struct FormCheck {
    pub form: EntryForm,                 // with canonicalised texts
    pub start_error: Option<String>,
    pub end_error: Option<String>,
    pub duration_error: Option<String>,
    pub ends_next_day: bool,
    pub long_warning: bool,              // duration above 16 hours
    pub can_save: bool,
}

/// Defaults for a new entry.
pub fn new_form(default_activity_id: Option<i64>, last_project: Option<ProjectRef>,
                now_local: NaiveDateTime) -> EntryForm;

pub fn form_from_entry<Tz: TimeZone>(entry: &EntryDetails, tz: &Tz) -> EntryForm;

/// Re-derives the linked fields after the user committed `edited`
/// (or changed the date: pass `TimeField::Start`).
pub fn recalc<Tz: TimeZone>(form: EntryForm, edited: TimeField, tz: &Tz) -> FormCheck;

/// The instants to store. Errors are `Validation` with the message to show.
pub fn resolve<Tz: TimeZone>(form: &EntryForm, tz: &Tz)
    -> Result<(DateTime<Utc>, Option<DateTime<Utc>>)>;

impl Db {
    /// Creates or updates, depending on `form.id`.
    pub fn save_form<Tz: TimeZone>(&mut self, form: &EntryForm, tz: &Tz,
                                   now: DateTime<Utc>) -> Result<TimeEntry>;
}
```

All of these follow the serialisation convention from step 01.

### Rules

**Defaults (`new_form`)**

| Field | Default |
|-------|---------|
| Date | today |
| End | now, rounded down to 5 minutes |
| Start | end minus one hour |
| Duration | `1:00` |
| Project | `last_project` — the caller passes the project of the most recent entry if it is not archived |
| Activity | the default activity |
| Ticket, description | empty |
| `last_edited` | `End` |

**Linking (`recalc`)** — parse with `parse_time_of_day` / `parse_duration` from step 04:

| The user committed | Then |
|--------------------|------|
| End | `duration = end − start` (an end earlier than the start means the next day); rewrite the duration text; `last_edited = End` |
| Duration | `end = start + duration`; rewrite the end text; `last_edited = Duration` |
| Start (or the date) | keep whichever of end / duration was edited last and recompute the other |

- A field that parses is rewritten in canonical form: `930` → `09:30`; durations as `H:MM` (`1,5` → `1:30`).
- A field that does not parse keeps the user's text and gets the core's message in its `*_error`; the other fields are left as they are.
- Start equal to end → `end_error = "Start and end are the same."`.
- `ends_next_day` is true when the computed end falls on the following local date.
- `can_save` is true when no field has an error. For a running entry only the start is checked.
- Running entry: `end_text` and `duration_text` stay empty; a start later than `now` is rejected at save time by the core (step 04).

**Keeping seconds (`resolve`)** — entries made by the timer have seconds in their instants, but the form shows minutes. If the form's date and start text equal the local date and `HH:MM` of `original_start`, the stored start is `original_start` unchanged; likewise for the end. Otherwise the instant is built from the text with zero seconds. Opening an entry and saving it without touching the times therefore changes nothing.

## Commands (`commands/entries.rs`)

| Command | Arguments | Returns | Does |
|---------|-----------|---------|------|
| `entry_form_new` | — | `EntryForm` | `new_form` with the default activity, the latest entry's project, and local now |
| `entry_form_edit` | `id` | `EntryForm` | `get_entry` + `form_from_entry`; `notFound` if it is gone |
| `entry_form_recalc` | `form`, `edited: "start" \| "end" \| "duration"` | `FormCheck` | `recalc` |
| `entry_form_save` | `form` | `()` | `save_form` |
| `delete_entry` | `id` | `()` | `delete_entry` |

## The dialog (`views/EntryDialog.svelte`)

```
┌──────────────────────────────────────────────────────┐
│  Add time entry                                      │
│                                                      │
│  Description                                         │
│  [ Did some work                                   ] │
│                                                      │
│  Ticket                  Project                     │
│  [ PROJ-123        ]     [ ● Webshop · Acme AB   ▾ ] │
│                                                      │
│  Activity                Date                        │
│  [ Programmering ▾ ]     [ 2026-12-08            ▾ ] │
│                                                      │
│  Start          End            Duration              │
│  [ 09:00 ]      [ 10:30 ]      [ 1:30 ]              │
│  Ends the next day                                   │
│                                                      │
│  Delete                          Cancel   [ Save ]   │
└──────────────────────────────────────────────────────┘
```

- Built on the base `Dialog`, 460 px wide. Title `Add time entry` or `Edit time entry`.
- `Delete` (ghost, danger text, far left) only when editing.
- The description field has focus on open.
- Project and activity use the pickers from step 08.
- **Time fields are plain text inputs.** While the user types, nothing is rewritten. On blur or Enter in one of them, call `entry_form_recalc(form, field)` and replace the local form with `check.form`; show `check.*Error` under the respective field. Changing the date also triggers a recalc.
- Hints under the time row, in muted text: `Ends the next day` when `endsNextDay`; `That is more than 16 hours — is it right?` (warning colour) when `longWarning`. Neither blocks saving.
- **Running entry:** the End and Duration inputs are disabled and show `Running`.
- `Save` is the primary button, disabled while `canSave` is false. `Cmd+Enter` saves from anywhere in the dialog. Before saving, recalc once more if a time field still has uncommitted text.
- Save → `entry_form_save(form)` through `mutate`. On a `validation` / `notFound` error keep the dialog open and show the message above the buttons. On success close and toast `Entry added` / `Entry saved`.
- If the saved entry's date is before `app.historyFrom`, move `historyFrom` back to that date before refreshing so the entry is visible.
- `Cancel` or Escape closes without saving. No "unsaved changes" prompt.

## Deleting

- From a row or from the dialog: `ConfirmDialog` — `Delete this entry?` with the entry's time range and description beneath, buttons `Cancel` / `Delete` (danger).
- Confirm → `delete_entry(id)`; toast `Entry deleted`. Deleting the running entry is the same as discarding the timer.
- There is no undo.

## Tests

Rust (`entry_form.rs`, time zone UTC+1 unless stated)
- `new_form` at 14:37 gives end `14:35`, start `13:35`, duration `1:00`, today's date, the default activity.
- Commit end: start `09:00`, end `1030` → end `10:30`, duration `1:30`.
- Commit duration: start `09:00`, duration `1,5` → duration `1:30`, end `10:30`.
- Commit start after duration was edited last: start `10:00` → end `11:30`. After end was edited last: start `10:00`, end stays `10:30`, duration `0:30`.
- End before start: start `23:00`, end `01:00` → duration `2:00`, `ends_next_day`, resolved end on the following date.
- Start equals end → `end_error` set, `can_save` false.
- Unparseable start → `start_error` carries the core's message, the text is preserved, other fields untouched.
- 17-hour duration → `long_warning` true, `can_save` true.
- `form_from_entry` for a running entry → empty end and duration texts; `resolve` yields `None` for the end.
- Keeping seconds: an entry 09:00:37–10:20:12 opened and resolved unchanged returns the original instants; after changing only the end text to `10:30`, the start keeps its 37 seconds and the end is 10:30:00.
- DST (`chrono_tz::Europe::Stockholm`): start `02:30` on 2027-03-28 → `start_error` mentions daylight saving time.
- `save_form` creates when `id` is `None`, updates otherwise, and returns `NotFound` for an unknown id.
- JSON shape of `EntryForm` and `FormCheck` (camelCase keys; `lastEdited` as `"end"` / `"duration"`).

Frontend
- Nothing beyond type checks: the dialog has no logic of its own. Add the commands to the mock (the mock's `recalc` may return the form unchanged with `canSave: true`).

## Manual checks

1. `Cmd+N`, enter yesterday 13:00–15:30 with a project and ticket, save → appears under Yesterday with duration `2:30`.
2. Edit it, type `3h` as duration, Tab → end shows `16:00`; save → the list updates.
3. Type `930` as start, Tab → becomes `09:30`.
4. Type `25:00` as start, Tab → message under the field, `Save` disabled, the text is still `25:00`.
5. Click the elapsed time of a running timer, move the start 30 minutes earlier, save → the clock jumps forward by 30 minutes.
6. Add an entry dated two months ago → the list extends to show it.
7. Open a timer-made entry and save without changes → its duration in the list is unchanged to the second (compare with `stund list` or the database).
8. Delete an entry → gone after confirmation; totals update.
9. The dialog is fully usable by keyboard: Tab order follows the layout, Escape cancels, `Cmd+Enter` saves, focus returns to the element that opened it.

## Acceptance criteria

- [x] All listed tests pass; the nine manual checks pass.
- [x] Every way of opening the dialog from the table at the top works.
- [x] The frontend contains no time or duration parsing.
- [x] `make check` passes.

## Out of scope

Undo, bulk edit, duplicating entries, a calendar view, overlap warnings.

## Build notes

Built 2026-12-09 on Linux; the dialog was exercised in headless Chromium against the mock, light and dark.

### Checked on a Mac (2026-12-09)

All nine manual checks pass in the real window on macOS 26.6 (Apple silicon), driven from inside the app: a temporary test hook ran scripts in the app's own webview against the real backend and took pictures of it. The hook was never committed. Key presses (`Cmd+N`, `Cmd+Enter`) were synthesised.

- Check 1: yesterday 13:00–15:30 with project and ticket appears under Yesterday as `2:30`.
- Check 2 and 3: `3h` as duration moves the end to 16:00; `930` becomes `09:30` and the end follows.
- Check 4: `25:00` keeps its text, shows `Could not read "25:00" as a time. Try 9, 930 or 09:30.` under the field, and `Save` is disabled.
- Check 5: moving the start of the running timer 30 minutes back makes the clock jump from 0:00:54 to 0:31:35.
- Check 6: an entry dated 2026-10-05 is added and the list extends to show it.
- Check 7: an entry made by the timer was opened and saved; its start and end in the database are unchanged to the second.
- Check 8: delete with confirmation; the totals update.

### Fixed on the Mac

- **An entry shorter than a minute can be opened and saved.** Such an entry shows the same minute as start and end, and the rule "start equal to end is an error" then refused to save it, so it could not even be given a project. `untouched_short` in `entry_form.rs` lets `recalc` and `resolve` keep the stored instants when both texts still show that minute. Typing the same time into both fields of any other form is refused as before. Test: `an_entry_shorter_than_a_minute_can_be_opened_and_saved`.

### Deviations

- **`EntryForm.activity`** was added next to `project`, so that an archived activity on an entry being edited still shows in the select. Without it the select would show `No activity` for such an entry.
- **`new_form` just after midnight.** The default is "the last hour", so at 00:22 the start is 23:20 on the previous day and the form's date is that day. The table above says "today"; with today's date the hour would lie in the future.
- **Durations are whole minutes in the form.** A typed duration is cut to whole minutes; less than one minute is `Duration must be at least one minute.` For an edited entry the duration shown is the difference between the two times shown (09:00:37–10:20:12 shows `1:20`), so the three fields agree with each other.
- **Keeping seconds** compares the local date and minute of the stored instant with what the form resolves to, as specified. This also keeps an entry in the repeated hour of the autumn clock change on its instant (tested).
- **Core additions:** `Db::latest_entry()`, for the project a new entry starts with. A project is suggested only when it can still be picked (neither it nor its client archived), and the default activity only when it is not archived.
- **Enter in Description or Ticket saves**, like `Cmd+Enter`. Enter in a time field commits that field.
- **Errors from saving** of kind `validation`, `notFound`, `conflict` and `inUse` are shown above the buttons and the dialog stays open; anything else is a toast.
- **`Cmd+N` and `Cmd+1…4` are ignored while a dialog is open.**
- **Deleting from inside the dialog** opens the confirmation on top of it; confirming closes both.
- The dialog and the delete confirmation are mounted once in `App.svelte` and driven by `state/entryDialog.svelte.ts`, because they are opened from several places.

