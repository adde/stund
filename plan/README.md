# Stund — build plan

**Stund** (Swedish for "a while") is a local, single-user time tracker in the style of Toggl. The logic is written in Rust and stores everything in a local SQLite file; the window is a Tauri app with a web frontend designed to look at home on a Mac. Primary platform is macOS.

This folder is the complete specification. Each numbered file is one build step with its own acceptance criteria. A model picking up a step should read this README first, then the step file, then any step files listed under "Depends on".

## What the app does

1. **Live timer** — start a timer, see it count, stop it. The running timer survives quitting the app.
2. **Classification** — every entry can have a project (projects are grouped by client) and an activity (e.g. Programmering, Möte), plus an optional ticket number and a description.
3. **Manual entries** — add or edit entries after the fact (date, start, end or duration).
4. **CSV export** — export a date range in exactly the format produced by [adde/ttsync](https://github.com/adde/ttsync), so the file imports into Tidig without manual adjustment.

## Steps

| # | File | Result | Depends on |
|---|------|--------|------------|
| 01 | [01-project-setup.md](01-project-setup.md) | Cargo workspace with the core and CLI crates | — |
| 02 | [02-database.md](02-database.md) | SQLite file, schema, migrations, seed data | 01 |
| 03 | [03-clients-projects-activities.md](03-clients-projects-activities.md) | Core API for clients, projects, activities | 02 |
| 04 | [04-time-entries-and-timer.md](04-time-entries-and-timer.md) | Core API for entries and the live timer, time parsing helpers | 03 |
| 05 | [05-csv-export.md](05-csv-export.md) | ttsync-compatible CSV export in the core | 04 |
| 06 | [06-cli.md](06-cli.md) | `stund` command-line tool over the core | 05 |
| 07 | [07-gui-foundation.md](07-gui-foundation.md) | Tauri app, command layer, frontend scaffold, design system, app shell | 04 |
| 08 | [08-gui-timer-and-entry-list.md](08-gui-timer-and-entry-list.md) | Timer bar and the list of entries by day | 07 |
| 09 | [09-gui-manual-entry-and-editing.md](09-gui-manual-entry-and-editing.md) | Add / edit / delete entries | 08 |
| 10 | [10-gui-projects-and-activities.md](10-gui-projects-and-activities.md) | Screens for managing clients, projects, activities | 07 |
| 11 | [11-gui-export.md](11-gui-export.md) | Export screen with preview | 05, 07, 09 |
| 12 | [12-macos-packaging.md](12-macos-packaging.md) | `Stund.app`, icon, install instructions | all |
| 13 | [13-tidig-import.md](13-tidig-import.md) | Clients, projects and activities imported from Tidig by pasting its JSON (added later) | 03, 10 |

Steps 01–06 are pure Rust, headless, and can be built and fully verified on Linux (including WSL). Steps 07–11 can be built on Linux — the frontend also runs in a plain browser against mock data, which is how its look is checked without a Mac — but must be looked at on a Mac before being called done. Step 12 can only be done on a Mac.

Build in numeric order. 06 can be skipped or postponed without blocking 07–12.

## Decisions

These are settled for the purpose of this plan. Changing one means revising the files named in the last column.

| Topic | Decision | Why | Affects |
|-------|----------|-----|---------|
| GUI | **Tauri 2**: Rust backend, web frontend in the system webview | Modern, clean, Mac-like UI with full control over the look; small binary; first-class bundling and menu bar support | 07–12 |
| Frontend | **Svelte 5 + TypeScript + Vite + Tailwind CSS 4**, package manager **pnpm** | Small runtime, little boilerplate, good fit for a single-window app | 07–11 |
| UI components | Hand-built on native elements (`<dialog>`, `<select>`, `<input type="date">`), no component library | Native elements give Mac behaviour for free in WKWebView; the app needs only about fifteen components | 07–11 |
| Where logic lives | All rules in the Rust core. The frontend displays data and collects input; it parses no times, rounds nothing, validates nothing | One implementation, tested in Rust | all |
| Storage | SQLite through **rusqlite** with the `bundled` feature | No system SQLite needed; synchronous API is enough for a local app | 02 |
| Time library | **chrono** | Mature, integrates with rusqlite and serde | 04, 05 |
| Structure | Cargo workspace: `stund-core` (all logic), `stund-cli`, `stund-app` (Tauri backend, in `app/src-tauri`); frontend in `app/` | Logic is testable without a window | all |
| Timestamps | Stored as UTC unix seconds; shown and grouped in the machine's local time zone | Simple, unambiguous, same model as Toggl | 02, 04, 05 |
| Ticket number | Separate field on the entry (ttsync parsed it out of `TICKET \| description`) | Cleaner input; the pipe shorthand is still accepted when typing | 04, 05 |
| Entry without project | Allowed while tracking, **skipped on export** with a visible warning | ttsync skips entries whose project has no client | 04, 05, 11 |
| CLI | A small `stund` binary is included | Not in the original request. Cheap on top of the core, mirrors the ttsync flags, gives an end-to-end check without a display | 06 |
| Name | **Stund** everywhere: app name, `Stund.app`, CLI command `stund`, crates `stund-core` / `stund-cli` / `stund-app`, data folder `stund`, database `stund.sqlite3`, variable `STUND_DB`, bundle identifier `local.stund` | One name, no leftovers of the working title | all |
| UI language | English | — | 07–11 |
| Windows | No work is spent on it | Tauri is cross-platform, nothing more is promised | — |

## Architecture

```
┌───────────────────────────────┐
│ Frontend (Svelte, in webview) │   display, input, design
└───────────────┬───────────────┘
                │  Tauri commands (JSON) + events
┌───────────────▼───────────────┐   ┌──────────────┐
│ stund-app (Tauri backend)     │   │  stund-cli   │   thin: translate requests,
│ commands · DTOs · watcher     │   │   (clap)     │   read clock and time zone
└───────────────┬───────────────┘   └──────┬───────┘
                │                          │
┌───────────────▼──────────────────────────▼───────┐
│                    stund-core                    │   all rules live here
│ db · catalog · entries · timer · export          │
│ entry_form · timeutil · settings                 │
└────────────────────────┬─────────────────────────┘
                         ▼
                SQLite file (WAL mode)
```

Rules that hold everywhere:

- **No business logic outside `stund-core`.** Validation, rounding, CSV formatting, time parsing, "only one running timer" — all in the core, all unit-tested. `stund-app` and `stund-cli` call core functions; the frontend calls `stund-app` commands.
- **The core never reads the clock or the time zone by itself.** Functions that need "now" take `now: DateTime<Utc>`; functions that need local dates take a `tz: &Tz where Tz: chrono::TimeZone`. `stund-app` and `stund-cli` pass `Utc::now()` and `chrono::Local`. Tests pass fixed values.
- **The frontend has no time-zone logic.** Local dates and clock times arrive from the backend as ready strings. The only arithmetic in the frontend is `now − start` for the ticking clock and formatting seconds as `H:MM:SS`.
- **The running timer is just a row with no end time.** There is no background process. Elapsed time is `now − start`, so the timer keeps "running" while the app is closed.
- **The GUI and CLI may be open at the same time.** The database uses WAL mode and a busy timeout; the Tauri backend polls `PRAGMA data_version` once a second and tells the frontend to reload when another process has written.
- **No network.** The app loads no remote content and makes no requests.

## Repository layout (target)

```
time-tracker/                  repository folder (keeps its current name)
├── Cargo.toml                 workspace manifest, shared dependency versions
├── rust-toolchain.toml
├── .gitignore
├── README.md                  user-facing: install, usage, where the data lives
├── Makefile                   check / test / dev / app / install
├── plan/                      this folder
├── crates/
│   ├── stund-core/
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── error.rs
│   │   │   ├── db.rs            open, pragmas, migrations
│   │   │   ├── migrations/      001_initial.sql, ...
│   │   │   ├── model.rs         plain structs (serde-serialisable)
│   │   │   ├── catalog.rs       clients, projects, activities
│   │   │   ├── entries.rs       entry CRUD and queries
│   │   │   ├── timer.rs         start / stop / continue / discard
│   │   │   ├── entry_form.rs    add/edit form logic (step 09)
│   │   │   ├── export.rs        ttsync CSV
│   │   │   ├── settings.rs
│   │   │   └── timeutil.rs      parsing and formatting of times and durations
│   │   └── tests/               integration tests against in-memory SQLite
│   └── stund-cli/src/main.rs
└── app/                         the desktop app (created in step 07)
    ├── package.json  pnpm-lock.yaml  vite.config.ts  tsconfig.json  index.html
    ├── src/                     frontend
    │   ├── main.ts  App.svelte  app.css
    │   └── lib/
    │       ├── api/             typed wrappers around Tauri commands + browser mock
    │       ├── state/           app state (Svelte runes)
    │       ├── components/      Button, TextField, Dialog, ProjectPicker, ...
    │       ├── views/           Timer, Projects, Activities, Export
    │       ├── format.ts        duration and date label formatting
    │       └── types.ts         TypeScript mirror of the backend DTOs
    └── src-tauri/               crate `stund-app`
        ├── Cargo.toml  build.rs  tauri.conf.json
        ├── capabilities/default.json
        ├── icons/
        └── src/
            ├── main.rs  lib.rs
            ├── state.rs         AppState { db: Mutex<Db> }
            ├── error.rs         CommandError
            ├── dto.rs           shapes sent to the frontend
            ├── watcher.rs       external-change and day-change events
            └── commands/        timer.rs, entries.rs, catalog.rs, export.rs
```

## Glossary

| Term | Meaning |
|------|---------|
| Client | A customer. Owns projects. Exported as `Kund`. |
| Project | Belongs to exactly one client. Exported as `Projekt`. |
| Activity | Kind of work (Programmering, Möte, …). Exported as `Aktivitet`. Corresponds to a Toggl tag in ttsync. |
| Ticket | Optional issue reference such as `PROJ-123`. Exported as `Ärendenummer`. |
| Entry | One block of time with start, end, and the fields above. |
| Running entry | The entry whose end is not set. At most one exists. |
| Catalog | Collective name for clients, projects and activities. |
| Command | A Rust function in `stund-app` that the frontend calls through Tauri. |
| DTO | A serialisable struct shaped for the frontend. |
| Tidig | The system the exported CSV is imported into. Names of clients, projects and activities must match Tidig exactly. |

## Working rules for whoever builds a step

1. **Read the step file to the end before writing code.** The acceptance criteria at the bottom define done.
2. **Add dependencies with `cargo add` and `pnpm add`, never by typing a version from memory.** Versions named in this plan were current on 2026-12-09 and are there for orientation.
3. **Check current documentation for Tauri and the frontend tools before using an API.** Configuration keys, plugin permissions and CLI flags in this plan describe intent; several of the tools (Tauri 2.13, Vite 8, TypeScript 7, Vitest 5, Tailwind 4.3) are newer than what a model may remember. If a name in the plan does not exist, use the current equivalent and keep the behaviour.
4. **When the plan and reality disagree, keep the behaviour and record the deviation** in a `## Build notes` section at the bottom of the step file. Do not silently change behaviour.
5. **Every step ends green:**
   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   # from step 07 on, additionally, in app/:
   pnpm check        # svelte-check, TypeScript strict
   pnpm test         # vitest
   pnpm build        # production build of the frontend
   ```
6. **Tests come with the code.** Each step lists the cases that must be covered. Rust tests use an in-memory database and fixed clocks; no test may depend on the current time, the machine's time zone, or the real data directory.
7. **Never touch the user's real database from tests or experiments.** Use `Db::open_in_memory()`, a temp file, or the `STUND_DB` environment variable.
8. **Frontend components never call `invoke` directly.** Every backend call goes through `app/src/lib/api`.
9. **Follow the design system in step 07.** Use its tokens and components; do not introduce one-off colours, sizes or a component library.
10. **Tick the step off** in the status list below when its acceptance criteria pass.
11. Keep to the scope of the step. Ideas go under "Later" below, not into the code.

## Status

- [x] 01 Project setup
- [x] 02 Database
- [x] 03 Clients, projects, activities
- [x] 04 Time entries and timer
- [x] 05 CSV export
- [x] 06 CLI
- [ ] 07 GUI foundation — builds and runs on the Mac; the traffic lights, window dragging and real key presses still need a person at the screen (see the step's build notes)
- [ ] 08 GUI timer and entry list — checked in the real app on the Mac; VoiceOver on the project picker is pending
- [x] 09 GUI manual entry and editing
- [x] 10 GUI projects and activities
- [ ] 11 GUI export — checked in the real app on the Mac; the native save sheet, `Show in Finder` and the import into Tidig are pending
- [ ] 12 macOS packaging — `Stund.app` is built, signed and installed; the part of the Mac review that takes eyes and hands is pending
- [ ] 13 Import from Tidig — built and checked in the real app with invented data; wants a try with the real documents from Tidig

## Definition of done for the whole app

On a Mac, starting from an empty database, a person can:

1. Launch `Stund.app`.
2. Create a client, a project under it, and an activity.
3. Start a timer with a description, pick project and activity, quit the app, relaunch, see the timer still counting, stop it.
4. Add yesterday's work as a manual entry with a ticket number.
5. Export "This week" and get a CSV whose bytes follow [05-csv-export.md](05-csv-export.md).

And the app looks and behaves like a current Mac app in both light and dark mode, as specified in [07-gui-foundation.md](07-gui-foundation.md).

## Later (explicitly not part of this plan)

- Idle detection, reminders, pomodoro.
- Reports and charts.
- Sync, accounts, or any network access.
- Importing from Toggl or from CSV. (Importing the catalog from Tidig was added as step 13.)
- Merging several entries into one export row per day and ticket before rounding (ttsync rounds each entry up on its own; this plan matches that).
- Billable flag, rates, tags beyond the single activity.
- Global hotkey, remembering window size and position. A menu bar item is described as a stretch goal in step 12.
- Developer ID signing, notarisation, auto-update.
- Translations of the UI.
