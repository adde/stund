# 12 — macOS packaging

**Goal:** a double-clickable `Stund.app` with an icon, a one-command build, install instructions, a final pass over Mac-specific behaviour and appearance, and a user-facing README. A menu bar item is described as a stretch goal.

**Depends on:** all previous steps.

**This step must be done on a Mac.** Tauri builds a macOS bundle only on macOS.

## Icon

1. Create `app/app-icon.png`, 1024 × 1024, in the style of current macOS app icons: a rounded-square tile with a simple, bold glyph (for example a stopwatch or a play triangle) on a soft gradient in the app's accent blue. Leave the transparent margin macOS icons have around the tile (the tile occupies roughly 824 × 824 of the canvas).
2. Generate every required size and format: `pnpm tauri icon app-icon.png` (run in `app/`). This fills `src-tauri/icons/`. Commit the source PNG and the generated icons.

## Bundle configuration (`tauri.conf.json`)

```jsonc
"bundle": {
  "active": true,
  "targets": ["app"],                      // add "dmg" only if a disk image is wanted
  "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png",
           "icons/icon.icns", "icons/icon.ico"],
  "category": "Productivity",
  "macOS": {
    "minimumSystemVersion": "13.0",
    "signingIdentity": "-"                 // ad-hoc signature
  }
}
```

- `minimumSystemVersion` 13.0 guarantees a WebKit recent enough for the CSS and elements the frontend uses (`<dialog>`, container queries, nesting, `color-mix`, Tailwind 4's baseline). If something newer is used, guard it or raise the minimum, and note it.
- The binary is built for the architecture of the Mac it is built on. A universal binary is not needed for a personal tool.
- An app built locally is not quarantined, so Gatekeeper does not block it. If the bundle is copied to another Mac, the receiver has to right-click → Open the first time, or run `xattr -dr com.apple.quarantine "Stund.app"`. Developer ID signing and notarisation are out of scope.
- The data directory does not depend on the bundle identifier (step 01), so the installed app, `pnpm tauri dev` and the CLI share one database. During development use `STUND_DB` to stay away from real data.

## Makefile additions

| Target | Does |
|--------|------|
| `app` | `cd app && pnpm install --frozen-lockfile && pnpm tauri build`, then prints the path of the `.app` (under `target/release/bundle/macos/`) |
| `install` | `app`, then replaces `/Applications/Stund.app` with the new bundle |
| `install-cli` | `cargo install --path crates/stund-cli` (puts `stund` in `~/.cargo/bin`) |

`install` deletes nothing other than the previous `/Applications/Stund.app` and never touches the data directory. `app` fails with a clear message when not run on macOS.

## Mac review

Things that can only be judged on a Mac. Go through all of them on the installed app, in light and dark mode. Fix what fails in the step it belongs to and note it there.

Behaviour
- `Cmd+Q` and the red close button quit the app; a running timer is still running after relaunch.
- `Cmd+1…4`, `Cmd+N`, `Cmd+E`, `Cmd+Enter`, Escape work as specified.
- `Cmd+A/C/V/X/Z` work in text fields; `Cmd+W` closes the window; the app menu shows `Stund` with About, Hide and Quit.
- `å ä ö` can be typed and are displayed in every field.
- The save dialog appears as a sheet attached to the window; `Show in Finder` works.
- The window can be dragged by the sidebar top and the toolbar; double-clicking those areas zooms the window as in other Mac apps; traffic lights are aligned with the sidebar content.
- Right-click shows no web context menu outside text fields. There is no way to select UI text by dragging, no rubber-band scrolling of the whole window, no hand cursor.
- Full keyboard access and VoiceOver: every control can be reached and is announced with a sensible name.

Appearance
- Text is crisp on a Retina display and matches the system font of neighbouring apps.
- Switching the system between light and dark updates the app immediately, without a flash.
- No white flash when the window opens in dark mode — set the window's background colour in the configuration to match `--bg` for each theme, or keep the window hidden until the frontend has painted (`visible: false` and show it from the frontend).
- Spacing, hairlines and radii are consistent across the four views; nothing looks like a web page (see the principles in step 07).
- Put the app next to a native one (Reminders, Notes, Settings) and adjust tokens where it looks out of place.

**Optional polish — sidebar vibrancy.** macOS sidebars are translucent. Tauri can apply this (`windowEffects` with the `sidebar` effect, which needs `transparent: true` and the `macos-private-api` feature and config flag) with the sidebar's CSS background made transparent. Try it; keep it only if it looks right in both modes, in full screen, and when the window is inactive. Otherwise stay with the solid `--bg-sidebar`. Note the outcome.

## User-facing `README.md` (repository root)

Replace the stub from step 01 with:

1. What the app is, in two sentences, and a screenshot of the Timer view (light and dark side by side).
2. **Install:** prerequisites (Rust via rustup, Node and pnpm, Xcode command line tools), `make install`, optional `make install-cli`.
3. **Use:** start and stop the timer; the `TICKET | description` shorthand; adding and editing entries; managing clients, projects and activities (names must match Tidig); exporting; keyboard shortcuts.
4. **Export format:** one paragraph and a three-line example, linking to `plan/05-csv-export.md` for the full rules. State the rounding rule plainly: each entry is rounded up to the next half hour.
5. **Your data:** the database path on macOS, how to back it up (copy the file while the app is closed, or the three `.sqlite3*` files together), the `STUND_DB` variable, and that automatic `.bak-v<n>` copies appear after upgrades that change the schema.
6. **CLI:** the command list from step 06, if built.
7. **Development:** `make check`, `make dev`, browser mode (`make web`), the layout of the repository, and a pointer to `plan/`.

## Acceptance criteria

- [ ] `make app` on a Mac produces `Stund.app`; double-clicking it opens the app with its icon in the Dock. *(Built and launched; the Dock icon has not been looked at.)*
- [ ] `make install` puts it in `/Applications`; it launches from Spotlight. *(Installed, and Spotlight has indexed it; launching from Spotlight has not been tried.)*
- [x] `codesign --verify --deep` on the bundle succeeds.
- [x] The full scenario under "Definition of done" in the plan README passes on the installed app. *(On the same bundle with a test hook added, see the build notes.)*
- [ ] Every item under "Mac review" passes, or is listed in the build notes with the reason it does not.
- [x] The README covers the seven sections above.
- [x] The installed app opens no outbound network connections (watch it with `nettop -p <pid>` or Little Snitch while using every view), and the content security policy from step 07 is unchanged.

## Stretch goal: menu bar item

Not required for done. Build it only when asked, behind a Cargo feature `tray` on `stund-app` that is off by default.

What it would do:

- A menu bar item with a small template icon and, while a timer runs, the elapsed time as text next to it (`0:42`, updated once a minute).
- Menu: `Start timer` / `Stop timer` (whichever applies), a disabled line with the running entry's description and project, `Open Stund`, `Quit`.
- With the feature on, closing the window hides it instead of quitting; `Quit` in the menu or `Cmd+Q` quits.

How:

- Tauri's built-in tray support (the `tray-icon` feature of the `tauri` crate): build the tray and its menu in `setup`, handle menu events there.
- `Start timer` / `Stop timer` call the same `_impl` functions as the commands, then emit `data-changed` so an open window refreshes.
- The watcher thread from step 07 already wakes once a second; let it also update the tray title and the menu item labels when the running state or the displayed minute changes.
- Hide-on-close: handle the window's close-requested event, prevent the close and hide the window; `Open Stund` shows and focuses it.
- The tray icon must be a monochrome template image so macOS tints it for light and dark menu bars.

Risks: hide-on-close changes what `Cmd+W` and the red button mean, and the Dock icon behaviour needs deciding (keep it; do not turn the app into a menu-bar-only agent). Time-box the attempt and note the outcome.

## Out of scope

Developer ID signing, notarisation, auto-update, Homebrew formula, Windows or Linux packages, launch at login.

## Build notes

Built 2026-12-09 on macOS 26.6 (Apple silicon) with Rust 1.100.1, Node 24.22.3 and pnpm 12.28.0. The session that built it could run commands but could not see the screen or press keys, so the app was checked from the inside: for the checks, a temporary hook in the Tauri backend ran scripts in the app's own webview against the real backend and took pictures of it. The hook was never committed, and the installed bundle is built without it.

### What was done

- **Icon.** `app/app-icon.svg` is the source: a white hourglass on a coral gradient tile (it replaced the first icon, a white stopwatch on a blue tile), 824 × 824 on the 1024 canvas. `app/app-icon.png` is rendered from it (`rsvg-convert -w 1024 -h 1024 app-icon.svg -o app-icon.png`) and `pnpm tauri icon app-icon.png` made the files in `src-tauri/icons/`. The Android and iOS sets it also writes were deleted.
- **Bundle configuration** as specified: target `app`, category Productivity, minimum macOS 13.0, ad-hoc signature. Without `signingIdentity: "-"` the bundle fails `codesign --verify --deep`; with it the check passes, also on the copy in `/Applications`.
- **Makefile:** `app`, `install` and `install-cli`. `install` copies with `ditto`.
- **No white flash.** The window is created hidden (`visible: false`) and shown from Rust when the page has finished loading (`on_page_load`). This needs no extra permission in the capability file.
- **README** rewritten with the seven sections. The screenshot is `docs/timer.png`, taken from the real app in light and dark. It shows the page without the title bar buttons.

### Definition of done

Run on the built bundle against a test database: create a client, a project and an activity; start a timer with a description, project and activity; quit and start the app again, the timer is still counting; stop it; add yesterday's work with a ticket number; export "This week". The file follows step 05 byte for byte in the properties checked (header, row order, rounding, `å ä ö`, no byte-order mark, one trailing newline).

### Mac review

Passed, read from the live page or measured:

- A running timer survives quitting the app.
- `å ä ö` display in every field and in the exported file.
- No web context menu outside text fields; UI text cannot be selected; no rubber-band scrolling; no hand cursor.
- The system font is used (`-apple-system`, 13 px).
- Light and dark render correctly in all four views, also at the minimum window size.
- No network: the installed app holds no sockets (`lsof -i -p <pid>`), and the content security policy is unchanged.
- Idle CPU: 0.0 % in the background; about 1 % in front, from the blinking text cursor.
- `make install` installs to `/Applications`; Spotlight indexes it; the real database was never created or touched.

Not checked, because it takes eyes or hands on the Mac. The list is also in `DECISIONS.md`:

- `Cmd+Q`, the red button and `Cmd+W`; the app menu with About, Hide and Quit; `Cmd+A/C/V/X/Z` in text fields.
- Real key presses for `Cmd+1…4`, `Cmd+N`, `Cmd+E`, `Cmd+Enter` and Escape. The handlers work with synthesised events.
- The save dialog as a sheet, and `Show in Finder`.
- Dragging the window by the sidebar top and the toolbar, double-click to zoom, and where the traffic lights sit.
- Full keyboard access and VoiceOver.
- That switching the system between light and dark updates the app at once, and that there is no flash when the window opens.
- How the app looks next to a native one, and the icon in the Dock.

### Not done

- **Sidebar vibrancy** was not tried. It has to be judged by eye in both modes, in full screen and with the window inactive. The sidebar keeps the solid `--bg-sidebar`.
- **The menu bar item** (stretch goal) was not built; it is to be built only when asked for.
