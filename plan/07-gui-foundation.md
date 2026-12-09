# 07 — GUI foundation: Tauri app, command layer, design system, app shell

**Goal:** the desktop app exists. It opens a Mac-style window with a sidebar and four empty views, talks to the core through a typed command layer, reloads when the database changes, and has the design system (tokens and base components) that steps 08–11 build their screens from.

**Depends on:** 04. (Steps 08–11 add to what is built here.)

> Tauri, Vite, Svelte, Tailwind and TypeScript all move fast. Configuration keys, CLI flags and plugin permission names below describe intent as of Tauri 2.13, Svelte 5.60, Vite 8, Tailwind 4.3, TypeScript 7. Check the current documentation before using them and record differences in the build notes at the bottom.

## Prerequisites

- **Node** 22.12 or newer (`node --version`). This machine has Node through `mise`; make sure a version is active in the repository.
- **pnpm** (`corepack enable pnpm`, or through `mise`). pnpm is the only package manager used; commit `pnpm-lock.yaml`.
- **macOS:** Xcode command line tools.
- **Linux / WSL** (for building and running the app during development):
  ```sh
  sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
      libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```
  Follow the Tauri "Prerequisites" page if the package names have changed. `sudo` needs the user; ask rather than work around it. Without these packages the frontend can still be developed and checked in a browser (see "Browser mode").

## Scaffold

Create the app in `app/`:

1. Frontend: a Vite project with the Svelte + TypeScript template (plain Svelte with Vite — **not** SvelteKit; there is one window and no routing).
2. Add Tailwind CSS 4 through its Vite plugin (`tailwindcss`, `@tailwindcss/vite`).
3. Add `@tauri-apps/cli` (dev), `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-opener`, an icon set (`@lucide/svelte`), and for tests `vitest` and `svelte-check`.
4. `pnpm tauri init` inside `app/` to create `src-tauri/` (use its non-interactive flags; see `pnpm tauri init --help`). Name the crate `stund-app`.
5. Add `app/src-tauri` to the workspace `members` in the root `Cargo.toml`, give the crate `version.workspace = true` and `[lints] workspace = true`, and add the Rust dependencies with `cargo add`: `tauri` (2.13), `tauri-build` (build dependency), `tauri-plugin-dialog`, `tauri-plugin-opener`, `serde`, `serde_json`, `chrono`, and `stund-core` by path.

`package.json` scripts:

| Script | Does |
|--------|------|
| `dev` | Vite dev server on port 1420 |
| `build` | Type-check, then Vite production build into `dist/` |
| `check` | `svelte-check` with TypeScript strict |
| `test` | `vitest run` |
| `tauri` | `tauri` |

Makefile additions: `dev` → `cd app && pnpm tauri dev`; `web` → `cd app && pnpm dev`; extend `check` with `pnpm check`, `pnpm test`, `pnpm build`.

TypeScript: `strict: true`, `noUncheckedIndexedAccess: true`. No `any` in application code.

### `tauri.conf.json` (essentials)

```jsonc
{
  "productName": "Stund",
  "identifier": "local.stund",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [{
      "title": "Stund",
      "width": 1040, "height": 720,
      "minWidth": 820, "minHeight": 520,
      "titleBarStyle": "Overlay",        // content extends under the title bar
      "hiddenTitle": true,
      "trafficLightPosition": { "x": 18, "y": 20 }
    }],
    "security": {
      "csp": "default-src 'self'; connect-src ipc: http://ipc.localhost; style-src 'self' 'unsafe-inline'; img-src 'self' data:"
    }
  }
}
```

The version comes from the workspace `Cargo.toml`. Bundle settings are added in step 12. The `connect-src` entry is what Tauri's own IPC needs; confirm the exact value against Tauri's CSP documentation. Nothing else may be added to the policy — the app loads no remote content.

### Capabilities (`src-tauri/capabilities/default.json`)

Grant only what is used: the core defaults, window dragging (`core:window:allow-start-dragging`), the dialog plugin's save dialog, and the opener plugin's "reveal in file manager". No filesystem, shell or HTTP permissions — all file writing happens in Rust commands.

## Backend (`app/src-tauri/src`)

### State

```rust
pub struct AppState {
    pub db: Mutex<Db>,
}
```

`lib.rs` opens the database with `Db::open_default()` before building the Tauri app. If that fails, show a native message dialog with the error and exit with code 1. Register the state, the plugins, the commands, and start the watcher in `setup`.

### Commands — the pattern every step follows

Each command is two functions:

```rust
// commands/timer.rs
#[tauri::command]
pub fn stop_timer(state: State<AppState>) -> Result<(), CommandError> {
    let mut db = state.db.lock().map_err(CommandError::internal)?;
    stop_timer_impl(&mut db, Utc::now())
}

fn stop_timer_impl(db: &mut Db, now: DateTime<Utc>) -> Result<(), CommandError> {
    db.stop_timer(now)?;
    Ok(())
}
```

- The `#[tauri::command]` wrapper locks the database and reads the clock (`Utc::now()`) and time zone (`chrono::Local`). **Wrappers are the only place in the app that does so.**
- The `_impl` function takes `&Db` / `&mut Db`, `now`, and a generic `tz`, and is what the tests call with an in-memory database.
- Commands are synchronous. Every call is a few milliseconds of SQLite work.
- Commands that change data return `()` or a small result; the frontend then fetches a fresh snapshot. Commands contain no rules — if a command needs an `if` about the domain, that logic belongs in `stund-core`.
- Command arguments arrive in camelCase from JavaScript (Tauri's default mapping to snake_case Rust parameters).

### Errors (`error.rs`)

```rust
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: ErrorKind,     // "validation" | "conflict" | "inUse" | "notFound" | "internal"
    pub message: String,
}
impl From<stund_core::Error> for CommandError { /* Db and Io map to "internal" */ }
```

For `internal`, the message sent to the frontend is `Something went wrong: <detail>`; also log the detail to stderr.

### The snapshot (`dto.rs`, `commands/snapshot.rs`)

One command returns everything the always-visible parts of the UI need:

```rust
#[tauri::command]
pub fn get_snapshot(state: State<AppState>, history_from: Option<NaiveDate>) -> Result<Snapshot, CommandError>

pub struct Snapshot {
    pub today: NaiveDate,
    pub week_start: NaiveDate,                 // Monday
    pub history_from: NaiveDate,               // echo; default today − 14 days
    pub tree: Vec<ClientWithProjects>,         // project_tree(false), for pickers
    pub activities: Vec<Activity>,             // list_activities(false)
    pub default_activity_id: Option<i64>,
    pub running: Option<EntryRow>,
    pub days: Vec<Day>,                        // newest first
    pub week_finished_seconds: i64,            // finished entries dated week_start..=today
}

pub struct Day {
    pub date: NaiveDate,
    pub finished_seconds: i64,
    pub entries: Vec<EntryRow>,                // finished entries only, newest first
}

/// One entry, ready to display. No time-zone work is left for the frontend.
pub struct EntryRow {
    pub id: i64,
    pub ticket: String,
    pub description: String,
    pub project: Option<ProjectRef>,
    pub activity: Option<ActivityRef>,
    pub start: i64,                            // unix seconds
    pub end: Option<i64>,
    pub date: NaiveDate,                       // local date of the start
    pub start_time: String,                    // "09:00" local, 24-hour
    pub end_time: Option<String>,              // "10:20"
    pub end_day_offset: i64,                   // 0, or 1 when the end is on the next local date, …
    pub seconds: Option<i64>,                  // None while running
}
```

- Entries come from `list_entries(start_of_day_utc(history_from), far future)` and are grouped with `group_by_day` from step 04.
- The running entry is **not** in any `Day.entries`. If its date is on or after `history_from`, a `Day` for that date exists even when it has no finished entries, so the frontend has somewhere to show the running total.
- The frontend adds the running entry's elapsed time to the matching day and, if `running.date >= weekStart`, to the week total.

### Watcher (`watcher.rs`)

A background thread started in `setup`, looping once a second:

1. Lock the database, read `data_version()`, unlock. If it differs from the last value seen, emit the event `data-changed` to the window. (SQLite's `data_version` only changes for commits made by *other* connections, so the app's own writes do not trigger it.)
2. If the local date differs from the last value seen, emit `day-changed`.

The frontend refreshes its snapshot on either event.

## Frontend (`app/src`)

### API layer (`lib/api/`)

| File | Contents |
|------|----------|
| `types.ts` (in `lib/`) | TypeScript interfaces mirroring every DTO, hand-written, camelCase. `AppError { kind, message }`. |
| `api/index.ts` | `export const api: Api` — the Tauri implementation inside the app, the mock in a plain browser (`isTauri()` from `@tauri-apps/api/core`) |
| `api/tauri.ts` | One typed function per command, each a thin `invoke` call. Converts a rejected call into a thrown `AppError`. Also `onDataChanged(cb)` / `onDayChanged(cb)` wrapping `listen`. |
| `api/mock.ts` | The same `Api` interface over in-memory fixture data. Loaded with a dynamic import behind `import.meta.env.DEV` so it is not in the production bundle. |

When a DTO changes in Rust, `types.ts` changes in the same commit. A Rust test per DTO asserts its JSON keys (see Tests), so drift shows up as a failing test rather than a blank field.

### Browser mode

`pnpm dev` and opening `http://localhost:1420` in a normal browser runs the whole UI against `mock.ts`. This is how the design is built and checked without a Mac or the webview libraries, and how screenshots can be taken with a headless browser.

The mock is deliberately dumb: a fixture with three clients, six projects, three activities, about twenty entries over two weeks and optionally a running timer; mutating calls make the obvious in-memory change and apply **no validation**. It exists to exercise layout and interaction, not rules. A banner `Mock data — not connected` shows at the bottom of the sidebar in this mode.

### State (`lib/state/app.svelte.ts`)

One module-level object built with Svelte 5 runes:

```ts
export const app = {
  snapshot: $state<Snapshot | null>(null),
  view: $state<'timer' | 'projects' | 'activities' | 'export'>('timer'),
  now: $state(Math.floor(Date.now() / 1000)),     // ticks once a second
  historyFrom: $state<string | null>(null),
  toasts: $state<Toast[]>([]),
};

export async function refresh(): Promise<void>;          // api.getSnapshot(historyFrom)
/** Run a mutating call, then refresh. Unexpected errors become a toast.
    validation / conflict / inUse errors are re-thrown so the caller can show them inline. */
export async function mutate<T>(call: () => Promise<T>): Promise<T>;
export function toast(message: string, kind?: 'info' | 'error'): void;
export const runningElapsed: number;   // derived: max(0, now − running.start), 0 when idle
```

(Adapt the shape to what runes allow at module level — a class with `$state` fields is the usual form.)

- `now` is updated by a one-second interval. Align the first tick to the next full second so the display does not stutter. Also update on `visibilitychange`, since timers are throttled while the window is hidden.
- On startup: `refresh()`, then subscribe to `data-changed` and `day-changed`.
- A failed `refresh` keeps the previous snapshot and shows an error toast.

### Formatting (`lib/format.ts`)

Pure functions, the only "logic" in the frontend:

| Function | Example |
|----------|---------|
| `formatHms(seconds)` | `3909` → `1:05:09` |
| `formatHm(seconds)` | `3909` → `1:05` |
| `dayLabel(date, today)` | `Today`, `Yesterday`, `Mon 7 Dec`, `Mon 7 Dec 2025` (year only when it differs) |
| `timeRange(row)` | `09:00–10:20`, `23:30–00:30 +1`, `09:00–…` while running |

`formatHms` / `formatHm` must agree with the Rust functions of the same name in step 04; test them with the same examples.

## Design system

The aim: a calm, current Mac app. Quiet surfaces, one accent colour, system typography, generous spacing, nothing decorative. If a screen looks like a web page — underlined links, hand cursors, large coloured buttons, heavy borders — it is wrong.

### Principles

1. **System first.** System font, system light/dark, native controls where they exist.
2. **Content over chrome.** Borders are hairlines; hierarchy comes from spacing, weight and colour, not boxes.
3. **One accent.** Blue marks the primary action and selection. Project colours are the only other colour, and only as small dots.
4. **Quiet until needed.** Row actions appear on hover and keyboard focus. Destructive actions are never the visual default.
5. **Fast.** Interactions respond instantly; motion is short and subtle.

### Tokens (`app.css`)

Define semantic CSS variables on `:root`, override them under `@media (prefers-color-scheme: dark)`, and expose them to Tailwind through its theme block so utilities such as `bg-surface`, `text-fg-muted`, `border-hairline` exist. Components use these utilities only — never raw hex values or Tailwind's default palette.

| Token | Light | Dark | Use |
|-------|-------|------|-----|
| `--bg` | `#FFFFFF` | `#1E1E20` | main content background |
| `--bg-sidebar` | `#F3F3F5` | `#18181A` | sidebar |
| `--bg-surface` | `#FFFFFF` | `#2A2A2D` | cards, popovers, dialogs |
| `--bg-subtle` | `#F5F5F7` | `#262629` | input backgrounds, table headers |
| `--bg-hover` | `rgb(0 0 0 / 0.04)` | `rgb(255 255 255 / 0.06)` | row and button hover |
| `--bg-active` | `rgb(0 0 0 / 0.08)` | `rgb(255 255 255 / 0.10)` | pressed, selected sidebar item |
| `--border` | `rgb(0 0 0 / 0.10)` | `rgb(255 255 255 / 0.10)` | hairlines |
| `--border-strong` | `rgb(0 0 0 / 0.18)` | `rgb(255 255 255 / 0.18)` | input borders |
| `--fg` | `#1D1D1F` | `#F5F5F7` | primary text |
| `--fg-muted` | `#6E6E73` | `#A1A1A6` | secondary text |
| `--fg-faint` | `#8E8E93` | `#6E6E73` | placeholders, decorative only |
| `--accent` | `#0066CC` | `#0A84FF` | primary button, focus ring, selection |
| `--accent-hover` | `#0059B3` | `#339CFF` | |
| `--accent-soft` | `rgb(0 102 204 / 0.12)` | `rgb(10 132 255 / 0.20)` | selected rows, tinted backgrounds |
| `--on-accent` | `#FFFFFF` | `#FFFFFF` | text on accent |
| `--danger` | `#D70015` | `#FF453A` | destructive actions, errors |
| `--warning` | `#B25000` | `#FF9F0A` | "no project", export warnings |
| `--running` | `#248A3D` | `#30D158` | running indicator |

These are starting values. **Contrast rule:** text and its background reach at least 4.5 : 1, icons and control boundaries at least 3 : 1, in both modes. Check each pairing that is actually used and adjust the value when it fails (white on the dark-mode accent is the known tight spot — darken that accent for filled buttons if needed). `--fg-faint` never carries information on its own.

| Scale | Values |
|-------|--------|
| Font family | `-apple-system, BlinkMacSystemFont, "SF Pro Text", system-ui, "Segoe UI", sans-serif` |
| Font sizes | 11 caption · 12 secondary · **13 body** · 15 section title (semibold) · 20 view title (semibold) · 30 timer (medium) |
| Numbers | `font-variant-numeric: tabular-nums` on every duration, time and total |
| Spacing | multiples of 4 px; 24 px page padding; 12 px between related controls |
| Radius | 6 controls · 8 list rows · 10 cards · 14 dialogs |
| Control height | 28 compact · 32 default · 40 timer bar |
| Shadow | popover: `0 8px 30px rgb(0 0 0 / 0.12), 0 0 0 0.5px rgb(0 0 0 / 0.10)`; dialog: larger and softer; nothing else has a shadow |
| Motion | 120 ms ease-out for hover and press, 160 ms for popovers and dialogs; all removed under `prefers-reduced-motion: reduce` |

### Native-feel rules

- `cursor: default` everywhere, including buttons. Text cursor only in text fields.
- `user-select: none` on everything except text fields and the export preview table.
- The page itself never scrolls or bounces: `html, body { height: 100%; overflow: hidden; overscroll-behavior: none }`. Scrolling happens in designated inner areas.
- Disable the webview's default context menu except inside text fields.
- Focus is visible **for keyboard users only** (`:focus-visible`): a 3 px ring in the accent colour at about 45 % opacity, offset by 1 px, like macOS.
- Buttons do not change size or shift when pressed; pressed state is a slight darkening.
- Empty areas of the sidebar top and the toolbar carry `data-tauri-drag-region` so the window can be dragged by them. Controls inside those areas must stay clickable.
- Leave the top-left 80 × 52 px of the sidebar empty for the traffic lights.
- No text is truncated without a `title` carrying the full value.
- Standard shortcuts work in text fields: `Cmd+A/C/V/X/Z`. (They depend on the default app menu Tauri creates on macOS — do not remove it.)

### Base components (`lib/components/`)

Build these in this step, each as a small Svelte component using the tokens. Later steps compose them and add only screen-specific pieces.

| Component | Notes |
|-----------|-------|
| `Button` | Variants: `primary` (accent fill), `secondary` (subtle fill, hairline border), `ghost` (no background until hover), `danger`. Sizes: compact, default. Optional leading icon. Disabled state at 45 % opacity. |
| `IconButton` | Square ghost button with one 16 px icon. Requires an `aria-label` and shows it as a tooltip (`title`). |
| `TextField` | Label (optional), input, hint or error line beneath. Error state: danger-coloured border and message, `aria-invalid`, message linked with `aria-describedby`. |
| `Select` | A native `<select>` with `appearance: none`, styled like `TextField`, with a chevron. Opens the native macOS menu. |
| `DateField` | A native `<input type="date">` styled like `TextField`. |
| `Dialog` | Wraps the native `<dialog>` opened with `showModal()`: focus trap and Escape for free. Centered, `--bg-surface`, radius 14, backdrop `rgb(0 0 0 / 0.25)`. Slots: title, body, footer (buttons right-aligned, primary rightmost). |
| `ConfirmDialog` | `Dialog` with a message, `Cancel` and a confirm button (danger variant for deletes). Initial focus on `Cancel`. |
| `Popover` | Anchored panel under a trigger, closes on outside click and Escape, returns focus to the trigger. |
| `SegmentedControl` | macOS-style segmented buttons for a small set of exclusive choices. Arrow keys move the selection (`role="radiogroup"`). |
| `ColorDot` | 8 px circle in a project colour. |
| `Pill` | Small rounded label; variants neutral and warning. |
| `EmptyState` | Centered icon, one line of text, optional button. |
| `Toasts` | Bottom-center stack. Info disappears after 4 s; errors stay 8 s and have a close button. `aria-live="polite"`. |
| `Toolbar` | 52 px bar at the top of the content area: view title on the left, action slot on the right, drag region in between, hairline at the bottom that appears only once the content beneath is scrolled. |

Icons: Lucide, 16 px, stroke width 1.75, `currentColor`. Icons that carry meaning without text need an accessible name.

### Accessibility baseline

- Every control is reachable and operable by keyboard, in a sensible tab order.
- Every input has a programmatic label; icon-only buttons have `aria-label`.
- State is never conveyed by colour alone (the "no project" marker has text; errors have text).
- The contrast rule above holds in both modes.
- `prefers-reduced-motion` removes transitions and the running pulse.

## App shell

```
┌────────────────┬──────────────────────────────────────────────────────────┐
│ ● ● ●          │  Timer                                    [+ Add entry]  │  toolbar (52)
│                ├──────────────────────────────────────────────────────────┤
│  ◷ Timer       │                                                          │
│  ▭ Projects    │                                                          │
│  ◇ Activities  │                    (view content,                        │
│  ⇩ Export      │               max width 880, centered,                   │
│                │                scrolls vertically)                       │
│                │                                                          │
│                │                                                          │
│ ● 0:42:17  ■   │                                                          │  mini timer
│ Webshop        │                                                          │
└────────────────┴──────────────────────────────────────────────────────────┘
   sidebar 216
```

- **Sidebar:** `--bg-sidebar`, hairline on its right edge. Four items with icon and label, 30 px tall, radius 6; the selected item has `--bg-active` and primary text, the others muted text. It is a `<nav>` with `aria-current="page"` on the selected item.
- **Mini timer** (sidebar bottom): visible in every view while a timer runs — a `--running` dot (gently pulsing), the elapsed time (`formatHms`), a stop `IconButton`, and beneath it the project or description, truncated. Clicking it (other than the stop button) switches to the Timer view. Hidden when nothing is running. Its stop button calls the `stop_timer` command, which this step implements as the first real mutation (the timer bar in step 08 reuses it).
- **Content:** the `Toolbar` with the view's title, then the view. In this step each view is an `EmptyState` placeholder.
- **Shortcuts:** `Cmd+1` … `Cmd+4` switch views (`Ctrl` on Linux).
- **Window title** stays `Stund` (it is hidden on macOS anyway).
- While `snapshot` is `null` at startup, show nothing but the shell (no spinner; loading takes milliseconds).

## Tests

Rust (`stund-app`)
- `get_snapshot` implementation against an in-memory database with fixed `now` and UTC+1: day grouping, `finished_seconds`, `week_finished_seconds`, `start_time` / `end_time` strings, `end_day_offset == 1` for an entry crossing midnight, the running entry absent from `days[..].entries` but its date present as a `Day`.
- `history_from` default is `today − 14 days`; entries before it are excluded.
- JSON shape: serialise a `Snapshot` with one of everything and assert the exact key set of `Snapshot`, `Day` and `EntryRow` (camelCase).
- `CommandError` from each `stund_core::Error` variant has the right `kind`; `Db` errors are `internal` and prefixed.

Frontend (`vitest`)
- `formatHms`, `formatHm` with the examples from step 04.
- `dayLabel` for today, yesterday, an earlier day this year, a day last year.
- `timeRange` for a same-day entry, an entry ending the next day, and a running entry.
- `runningElapsed` never goes negative when `now` is slightly before `start`.

## Manual checks

1. `pnpm dev` in a browser: the shell renders with mock data, in light and dark (toggle the system or browser setting). Take a screenshot of each and compare against the principles above.
2. `pnpm tauri dev`: the window opens; on macOS the traffic lights sit inside the sidebar and the window can be dragged by the sidebar top and the toolbar.
3. `Cmd+1…4` switch views; Tab moves through the sidebar items with a visible focus ring; mouse clicks show no ring.
4. Start a timer from a terminal (`stund start test`, step 06) → within about a second the mini timer appears and counts; its stop button stops it.
5. Resize to the minimum window size: nothing overlaps or scrolls horizontally.
6. Idle CPU use is negligible.

## Acceptance criteria

- [x] `make check` passes, including `pnpm check`, `pnpm test`, `pnpm build`.
- [ ] The six manual checks pass (2 and the Mac-specific part of it on a Mac; 4 only if step 06 is built).
- [x] No `invoke(` outside `lib/api/tauri.ts`; no hex colour outside `app.css`; no `Utc::now()` or `Local` outside command wrappers and the watcher.
- [x] Every base component in the table exists and is shown on a development-only gallery page (reachable in browser mode at `?gallery`) in all its variants and states, in light and dark.
- [x] The production bundle does not contain the mock (`grep` the `dist/` output for the banner text).

## Out of scope

The timer bar and entry list (08), dialogs for entries (09), catalog screens (10), export (11), bundling and icon (12), window vibrancy (12, optional).

## Build notes

Built 2026-12-09 on Linux (WSL) without the webview libraries; the user does not run the app on Linux. Tauri 2.13.0, Svelte 5.60, Vite 8.4, Tailwind 4.3.5, Vitest 5.1, pnpm 12.28, Node 24.22 (pinned in `mise.toml`).

### Checked on a Mac (2026-12-09)

Checked in the real window on macOS 26.6 (Apple silicon), driven from inside the app: a temporary test hook ran scripts in the app's own webview against the real backend and took pictures of it. The hook was never committed.

- `make check` passes natively, including `check-gui`. `pnpm tauri build` produces the bundle on the first try; nothing in the window code had to change for macOS.
- Check 1 and 5: all four views in light and dark with San Francisco, and at the minimum window size. Nothing overlaps and nothing scrolls sideways.
- Check 3: `Cmd+1…4` switch views (the key events were synthesised, see below).
- Check 4: `stund start` and `stund stop` in a terminal show up in the open app within about a second, without disturbing the description field.
- Check 6: 0.0 % CPU with the app in the background. In front, about 1 % in the app and 1.5 % in its web process, which is the blinking text cursor of the focused description field.
- The webview's context menu is suppressed outside text fields, UI text cannot be selected, buttons keep the arrow cursor, and the page cannot rubber-band (read from the live page).

### Still needs a person at the Mac

The session that did the checks could not see the screen or press keys. Left for the user:

- Check 2: the traffic lights sit well in the sidebar, and the window drags by the sidebar top and the toolbar. The drag regions are in place (sidebar top 215 × 52, toolbar 824 × 52); only the look and feel is unchecked.
- Real key presses for `Cmd+1…4`. The handlers work; whether macOS delivers the keys to the page was not tried.
- Tab through the sidebar: a focus ring with the keyboard, none with the mouse.

### The window code is behind a Cargo feature

Tauri cannot be compiled on a machine without the system webview libraries, and then `cargo test --workspace` would fail for the whole workspace. So:

- `stund-app` has a feature **`gui`**, off by default, that pulls in `tauri`, `tauri-build` and the two plugins. Without it the crate is its command implementations (`*_impl`), DTOs and error type, which build and test anywhere.
- `tauri.conf.json` sets `build.features: ["gui"]`, so `pnpm tauri dev` and `pnpm tauri build` turn it on. The binary has `required-features = ["gui"]`.
- In each command file the Tauri wrappers are in a submodule `cmd` (`commands::timer::cmd::stop_timer`), compiled only with `gui`. `state.rs`, `watcher.rs` and `run()` likewise.
- `make check` covers the workspace without `gui`. **`make check-gui`** lints the window code: natively on a Mac (where it is part of `make check`), and elsewhere by type-checking for `aarch64-apple-darwin` with zig and cargo-zigbuild (`mise x zig -- make check-gui`). That cross-check was run for this step and passes, so the Tauri API calls, the capability file and the configuration are verified by the compiler even though the app has not been started.

### Other deviations

- **TypeScript 6.0.3, not 7.** The current Vite Svelte template pins `~6.0.3`; `svelte-check` needs the JavaScript compiler API. `strict` and `noUncheckedIndexedAccess` are on.
- **Icons in `src-tauri/icons/`** are the Tauri defaults from `tauri init`; step 12 replaces them.
- **Startup failure.** When the database cannot be opened, a minimal second Tauri app is started that hides the window, shows the message in a native dialog (dialog plugin) and exits with code 1.
- **`notFound` messages** are worded for the user in `error.rs`: `That entry no longer exists.`
- **Content security policy.** As in the plan. Tauri applies it to the assets it serves itself; in `tauri dev` the page comes from the Vite server and is not subject to it (read from the Tauri source), so no `devCsp` is needed.
- **Snapshot.** The entry query starts at the earlier of `history_from` and the Monday of this week, so the week total is right even when the history starts later.
- **State.** `mutate` re-throws inline errors and shows every other error as a toast (then refreshes, since the snapshot is probably stale). `act(call)` is `mutate` for buttons that have no inline place for an error: everything becomes a toast and it resolves to a boolean.
- **API.** `initApi()` is awaited in `main.ts` before the app is mounted; `api` is assigned there. The mock and the gallery are behind `import.meta.env.DEV` and are not in `dist/`.
- **Mock variants:** `?mock=idle` (no running timer), `?mock=stale` (timer running for 14 hours), `?mock=empty` (empty database). `?theme=dark` / `?theme=light` force an appearance; `data-theme` does the same for a subtree and is how the gallery shows both modes side by side.
- **Extra components:** `Icon` (Lucide at 16 px, stroke 1.75), `View` (toolbar plus the scrolling content area, with an optional pinned part), `Sidebar`, `MiniTimer`.
- **Hex colours outside `app.css`:** only project colours as data, in the mock fixture and the gallery.

### Tokens changed for the contrast rule

`src/lib/contrast.test.ts` reads `app.css` and checks every text/background pairing in use at 4.5 : 1 and icons and control boundaries at 3 : 1, in both modes. To pass it:

| Token | Plan | Now | Why |
|-------|------|-----|-----|
| `--fg-muted` | `#6E6E73` / `#A1A1A6` | `#636366` / `#AEAEB2` | muted text on hovered rows and on pills |
| `--border-strong` | 18 % | 45 % black / 40 % white | input borders at 3 : 1 |
| `--danger` (dark) | `#FF453A` | `#FF6961` | error text on dialogs |
| `--warning` (light) | `#B25000` | `#A34A00` | text on the warning tint |

Added: `--accent-fill` / `--accent-fill-hover` and `--danger-fill` / `--danger-fill-hover` (filled buttons; dark mode uses `#0071E3` and `#D92D20` so white text reaches 4.5 : 1), `--accent-text` (accent-coloured text; `#6CB4FF` in dark), `--warning-soft`, `--warning-border`, `--focus-ring`, `--backdrop`, and the two shadow values. Tailwind's default palette, type scale, radii and shadows are switched off in the theme.

