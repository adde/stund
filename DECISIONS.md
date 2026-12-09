# Decisions waiting for you

Steps 01–11 of the plan were built on 2026-12-09 on the Windows machine (WSL) without stopping to ask. The same day the app was built on the Mac, three faults found there were fixed, and step 12 was done: `Stund.app` is built, signed and installed in `/Applications`.

Each item below is a point where I had to choose, or something only you can do. Small deviations that need no answer are in the `## Build notes` at the bottom of each step file in `plan/`.

## Needs an answer

### 1. Look at the app with your own eyes

I could run commands on the Mac but could not see the screen or press keys. So I checked the app from the inside, with a temporary test hook that ran scripts in the app's real window and took pictures of it. That covered the behaviour and the layout. What is left takes a person, about ten minutes. Open `/Applications/Stund.app` and try:

- [ ] The icon in the Dock looks right. Say if you want another one (item 14).
- [ ] The window opens without a white flash, also in dark mode.
- [ ] The three window buttons sit well in the sidebar. The window drags by the sidebar top and by the toolbar; a double-click there zooms it.
- [ ] `Cmd+1` … `Cmd+4`, `Cmd+N`, `Cmd+Enter` in the entry dialog, `Cmd+E` in Export, Escape.
- [ ] `Cmd+A/C/V/X/Z` in a text field. `Cmd+W` and `Cmd+Q`. The app menu shows `Stund` with About, Hide and Quit.
- [ ] `Export CSV…` opens the save dialog as a sheet on the window with `time-entries.csv` in Downloads, and `Show in Finder` on the toast reveals the file.
- [ ] Switching the system between light and dark changes the app at once.
- [ ] Tab moves through the controls with a visible focus ring. With VoiceOver on, the project picker reads out its options.
- [ ] `Continue` on a row in the list starts a new timer with the same fields.
- [ ] It looks at home next to Notes or Reminders.

Opening the app this way creates your real database, `~/Library/Application Support/stund/stund.sqlite3`. It does not exist yet. To try things without it, start the app from a terminal:

```sh
STUND_DB=/tmp/stund-try.sqlite3 /Applications/Stund.app/Contents/MacOS/stund-app
```

Steps 09 and 10 are ticked off. Steps 07, 08, 11 and 12 wait for the list above; each step's build notes say which lines belong to it.

### 2. Import an exported file into Tidig

Manual check 7 of step 11. It is the real test of the CSV format and only you can do it. The format matches ttsync's source and a golden file byte for byte, and the file the app wrote on the Mac has the right header, rounding, `å ä ö` and line endings, so I expect it to work.

### 3. Try the Tidig import with the real documents

Step 13. `Import from Tidig…` is in the Projects and the Activities view. I tried it in the real app with invented data in the size of yours (258 customers, 10 activities, one customer's projects), not with your documents: I did not want your employer's customer list in files or in the repository. Paste the customers document first, then a customer's projects.

## What I did — say if you want it otherwise

### 4. `stund` without a command

**What I did:** it prints the version and the database path, creates the database if it is missing, and points to `--help`.
**Why:** steps 01 and 02 require exactly this of `cargo run -p stund-cli`; step 06 does not say what happens without a command.
**Alternative:** print the help text, as most command-line tools do.

### 5. Order of entries in `stund list`

**What I did:** days newest first, and inside a day the entries in the order they happened (09:00 before 13:00).
**Why:** the example output in `plan/06-cli.md` shows this, while the sentence above it says "newest first". I followed the example.
**Alternative:** newest first inside the day too, like the entry list in the app.

### 6. An archived default activity

**What I did:** `stund start`, `stund add` and the app leave the activity empty when the default activity has been archived. The export still writes its name for entries without an activity, as step 05 specifies.
**Why:** archiving means "do not offer this for new entries"; the plan does not cover the combination.
**Alternative:** keep using the default activity for new entries even when it is archived.

### 7. Backup before a database upgrade

**What I did:** the backup `stund.sqlite3.bak-v<n>` is written with SQLite's `VACUUM INTO` instead of a file copy.
**Why:** a file copy can miss the most recent changes when the app and the CLI have the database open at the same time. The backup has the same name and content as the plan describes.
**Alternative:** a plain file copy, as the plan words it.

### 8. The window code is behind a Cargo feature (step 07)

**What I did:** `stund-app` only pulls in Tauri when built with the feature `gui`, which is off by default. The Tauri CLI turns it on, so `make dev` and `make app` work as usual; `make check` on a Mac checks it too.
**Why:** without the webview libraries Tauri does not compile, and then `cargo test --workspace` would fail on the Windows machine. With the feature off, the commands' logic still builds and is tested there.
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

### 12. An entry shorter than a minute can be edited (step 09, found on the Mac)

**What I did:** an entry that starts and ends within the same minute can be opened and saved, for example to give it a project. Its times are kept to the second.
**Why:** the form shows such an entry with the same start and end, and the plan's rule "start equal to end is an error" then blocked `Save`. The entry could only be deleted.
**Alternative:** the plan's rule without the exception.

### 13. Changing the default activity updates the idle timer card (step 08, found on the Mac)

**What I did:** after `Make default` on another activity, the timer card preselects it at once, unless you had already picked a different activity for the next timer.
**Why:** before, the card kept the old default until one timer had been started, which fails manual check 7 of step 10.
**Alternative:** none that passes the check.

### 14. The icon (step 12)

**What I did:** a white hourglass on a coral gradient tile. The source is `app/app-icon.svg`.
**Why:** you picked it from eight proposals, to replace the first icon (a white stopwatch on a blue tile) with a more modern one.
**Alternative:** any other glyph or colour; changing the SVG and running two commands (in the step's build notes) replaces every size.

### 15. How the white flash is avoided (step 12)

**What I did:** the window is created hidden and shown when the page has loaded.
**Why:** the other way the plan offers, a window background colour in the configuration, takes one value and cannot match both light and dark.
**Alternative:** set the background colour from Rust by theme before showing the window. It is only worth doing if you still see a flash.

### 16. Sidebar translucency and the menu bar item (step 12)

**What I did:** neither. The sidebar has its solid colour.
**Why:** the plan says to keep translucency only if it looks right in both modes, in full screen and with the window inactive, and I cannot judge that without seeing the screen. The menu bar item is a stretch goal to be built only when asked for.
**Alternative:** ask for either and I will build it for you to look at.

### 17. The Tidig import never deletes (step 13)

**What I did:** an import adds what is new and renames what was renamed in Tidig. A client or project that has left Tidig is named in the dialog and otherwise left alone.
**Why:** you may have time tracked on it, and a document that was copied incompletely must not be able to remove anything.
**Alternative:** archive what is no longer in Tidig.

### 18. All customers are imported (step 13)

**What I did:** every active customer in the document becomes a client, a few hundred in your case. The Projects view got a filter field and a switch `Only clients with projects` to stay usable; the project picker in the Timer only lists clients that have projects, so it is not affected.
**Why:** you asked for all of them, and it means a customer's projects can be pasted later without first adding the customer.
**Alternative:** tick the customers to import in the dialog, and import only those.

### 19. Inactive customers and projects are not imported (step 13)

**What I did:** anything Tidig marks as inactive is skipped when it is new, and listed under `Not imported`. If it is already in the app it is kept.
**Why:** you cannot report time on it in Tidig.
**Alternative:** import it archived.

### 20. The database changed layout (step 13)

**What I did:** clients and projects now store the id they have in Tidig, which is what lets a rename in Tidig be recognised. The database went from version 1 to 2; an existing one is backed up as `stund.sqlite3.bak-v1` when the new app first opens it.
**Why:** without the id, a customer renamed in Tidig would show up as a new client next to the old one.
**Alternative:** match by name only and have no migration.

## Settled

- **License:** MIT. `LICENSE` names `adde` as the copyright holder, taken from the Git author name; change that line if you want your full name there.
- **Node and pnpm:** installed through `mise` and pinned in `mise.toml` (Node 24.22.3, pnpm 12.28.0).
- **Rust on the Mac:** installed with the official rustup installer, as you chose.
- **Branch:** the work lives on `main`, which is the default branch on GitHub. The build branch `steps-07-11` was deleted once `main` had everything.

## For your information

- **Installed on the Mac on 2026-12-09:**
  - Rust 1.100.1 with rustup, into `~/.cargo` and `~/.rustup`. The installer added a line that puts `cargo` on your `PATH` to `~/.zshenv`, `~/.profile`, `~/.bash_profile` and `~/.bashrc`. Open a new terminal to pick it up.
  - pnpm 12.28.0 through `mise install`, after `mise trust` on the project's `mise.toml`.
  - `/Applications/Stund.app`, by `make install`.
- **Your real database was never touched.** All tests and trial runs used temporary files. `~/Library/Application Support/stund/` does not exist yet; it is created the first time you open the app or run `stund` without `--db` or `STUND_DB`.
- **The app makes no network connections.** The installed app held no sockets while running.
- **`make check` passes on the Mac:** formatting, lints with warnings as errors (including the window code), 232 Rust tests, 154 frontend tests, and the production build of the frontend.
- **The test hook is gone.** It was never committed, and the installed app was built without it.
- **`stund` is not on your `PATH` yet.** `make install-cli` puts it in `~/.cargo/bin`.
- **Left on the Windows machine from steps 07–11**, none of it needed on the Mac: the Rust target `aarch64-apple-darwin`, `cargo-zigbuild`, zig 0.17.1 (through `mise`), and a headless Chromium in `~/.cache/ms-playwright` (about 290 MB), which can be deleted at any time.
- **TypeScript is 6.0.3, not 7** as the plan says: the current Svelte tooling needs it.
- **The CSV format was checked against the ttsync source** (`src/main.go` on GitHub), not only against the plan. They agree. The golden-file test compares the export byte for byte.
