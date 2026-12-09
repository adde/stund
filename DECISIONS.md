# Decisions waiting for you

Steps 01–11 of the plan were built on 2026-12-09 without stopping to ask. Each item below is a point where I had to choose. The app works as described under "What I did"; change it if you want the alternative. Small deviations that need no answer are in the `## Build notes` at the bottom of each step file in `plan/`.

## Needs an answer

### 1. Look at the app on a Mac

Steps 07–11 are built and committed but none of them is ticked off: the plan requires each to be looked at on a Mac, and the app has only run in a headless browser against mock data. Each step file in `plan/` has a "Still to do on a Mac" list in its build notes. The first thing to try is `make dev`; if the Tauri window does not start, that is the place to begin. `make check` on the Mac also lints the window code natively.

### 2. Import an exported file into Tidig

Manual check 7 of step 11. It is the real test of the CSV format and only you can do it. The format matches ttsync's source and a golden file byte for byte, so I expect it to work.

### 3. Which branch should the work live on?

`main` is still at the plan commit. Steps 01–06 are on `steps-01-06` and steps 07–11 on `steps-07-11`, which builds on it. Both fast-forward: `git checkout main && git merge --ff-only steps-07-11` brings `main` up to date with everything.

## What I did — say if you want it otherwise

### 4. `stund` without a command

**What I did:** it prints the version and the database path, creates the database if it is missing, and points to `--help`.
**Why:** steps 01 and 02 require exactly this of `cargo run -p stund-cli`; step 06 does not say what happens without a command.
**Alternative:** print the help text, as most command-line tools do.

### 5. Order of entries in `stund list`

**What I did:** days newest first, and inside a day the entries in the order they happened (09:00 before 13:00).
**Why:** the example output in `plan/06-cli.md` shows this, while the sentence above it says "newest first". I followed the example.
**Alternative:** newest first inside the day too, like the entry list in the app will be.

### 6. An archived default activity

**What I did:** `stund start` and `stund add` leave the activity empty when the default activity has been archived. The export still writes its name for entries without an activity, as step 05 specifies.
**Why:** archiving means "do not offer this for new entries"; the plan does not cover the combination.
**Alternative:** keep using the default activity for new entries even when it is archived. Steps 08–09 have the same question for the preselected activity in the app; I will do the same there unless you say otherwise.

### 7. Backup before a database upgrade

**What I did:** the backup `stund.sqlite3.bak-v<n>` is written with SQLite's `VACUUM INTO` instead of a file copy.
**Why:** a file copy can miss the most recent changes when the app and the CLI have the database open at the same time. The backup has the same name and content as the plan describes.
**Alternative:** a plain file copy, as the plan words it.

### 8. The window code is behind a Cargo feature (step 07)

**What I did:** `stund-app` only pulls in Tauri when built with the feature `gui`, which is off by default. The Tauri CLI turns it on, so `make dev` and bundling work as usual; `make check` on a Mac checks it too.
**Why:** without the webview libraries Tauri does not compile, and then `cargo test --workspace` would fail on this machine. With the feature off, the commands' logic still builds and is tested here.
**Alternative:** always build Tauri, and accept that nothing in the workspace can be tested on Linux without the libraries.

### 9. Colours changed for contrast (step 07)

**What I did:** made muted text slightly darker, input borders clearly darker (45 % instead of 18 % black), and added separate colours for filled buttons and accent-coloured text in dark mode. A test now checks every pairing.
**Why:** the plan's own rule (4.5 : 1 for text, 3 : 1 for control borders) failed with its starting values.
**Alternative:** input borders as faint as macOS draws them. They would look more native and fail the rule.

### 10. Column widths in the entry list (step 08)

**What I did:** narrower fixed columns than the plan lists (ticket 80, project 168, activity 104, time 100, duration 44, actions 72).
**Why:** the plan's widths add up to more than the window allows; the description would have had 50–150 px.
**Alternative:** keep the plan's widths and hide the Activity column at the default window size.

### 11. "Load older entries" (step 08)

**What I did:** the button is shown exactly when older entries exist; the backend reports that.
**Why:** the plan's rule (hide after two loads that found nothing) leaves a pointless button on a new database and no way to reach old entries after a long break.
**Alternative:** the plan's rule.

## Settled

- **License:** MIT. `LICENSE` names `adde` as the copyright holder, taken from the Git author name; change that line if you want your full name there.
- **Node and pnpm:** installed through `mise` and pinned in `mise.toml` (Node 24.22.3, pnpm 12.28.0). No `sudo` involved.
- **Webview libraries on Linux:** not needed; you will not run the app on this machine.

## For your information

- **Tools I installed on this machine for steps 07–11**, all without `sudo`: the Rust target `aarch64-apple-darwin`, `cargo-zigbuild` (in `~/.cargo/bin`) and zig 0.17.1 (through `mise`), which together type-check the Tauri code for macOS from Linux; and a headless Chromium (in `~/.cache/ms-playwright`, about 290 MB) for looking at the UI. None of them is needed on the Mac. The Chromium can be deleted at any time.
- **TypeScript is 6.0.3, not 7** as the plan says: the current Svelte tooling needs it.
- **The app icons are Tauri's defaults**; step 12 replaces them.
- **Rust was installed on this machine** with rustup (version 1.100.1), into `~/.cargo` and `~/.rustup`. The installer added one line to `~/.bashrc` and `~/.profile` that puts `cargo` on your `PATH`. Open a new terminal to pick it up.
- **Your real database was never touched.** All tests and trial runs used temporary files; `~/.local/share/stund/` does not exist yet. It is created the first time you run `stund` without `--db` or `STUND_DB`.
- **The CSV format was checked against the ttsync source** (`src/main.go` on GitHub), not only against the plan. They agree. The golden-file test compares the export byte for byte.
- **`make check` passes:** formatting, lints with warnings as errors, 205 Rust tests, 143 frontend tests, and the production build of the frontend.
