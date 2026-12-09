# 10 — GUI: managing clients, projects and activities

**Goal:** the `Projects` and `Activities` views let the user maintain the catalog: add, rename, recolour, move, archive, unarchive and delete.

**Depends on:** 07 (and the core API from 03).

Both views show this note under the toolbar, in muted 12 px text:

> Names are exported exactly as written. They must match the names in Tidig.

## Commands (`commands/catalog.rs`)

One read:

```rust
#[tauri::command]
pub fn get_catalog(state: State<AppState>, include_archived: bool) -> Result<Catalog, CommandError>

pub struct Catalog {
    pub clients: Vec<CatalogClient>,          // from project_tree(include_archived)
    pub activities: Vec<CatalogActivity>,     // from list_activities(include_archived)
    pub default_activity_id: Option<i64>,
}
pub struct CatalogClient   { pub client: Client, pub projects: Vec<CatalogProject> }
pub struct CatalogProject  { pub project: Project, pub entry_count: i64 }
pub struct CatalogActivity { pub activity: Activity, pub entry_count: i64 }
```

Writes, each a direct pass-through to the core function of the same name, returning `()`:

| Command | Arguments |
|---------|-----------|
| `create_client` | `name` |
| `rename_client` | `id`, `name` |
| `set_client_archived` | `id`, `archived` |
| `delete_client` | `id` |
| `create_project` | `clientId`, `name`, `color: string \| null` |
| `update_project` | `id`, `change: { clientId?, name?, color? }` |
| `set_project_archived` | `id`, `archived` |
| `delete_project` | `id` |
| `create_activity` | `name` |
| `rename_activity` | `id`, `name` |
| `set_activity_archived` | `id`, `archived` |
| `delete_activity` | `id` |
| `set_default_activity` | `id` |

Also expose the palette: `project_colors() -> Vec<String>` returning `PROJECT_COLORS`, so the swatches are not duplicated in TypeScript.

The views fetch `get_catalog` when opened, after each of their own mutations, and on the `data-changed` event. The global snapshot is refreshed as usual by `mutate`, which keeps the pickers in the Timer view current.

## Projects view (`views/Projects.svelte`)

```
  Projects                                        Show archived ◯    [+ Add client]

  Names are exported exactly as written. They must match the names in Tidig.

  Acme AB                                                         + Project   ···
  ┌────────────────────────────────────────────────────────────────────────────┐
  │ ● Webshop                                              12 entries     ···  │
  │ ● Support                                               0 entries     ···  │
  └────────────────────────────────────────────────────────────────────────────┘

  Beta AB   Archived                                                          ···
  ┌────────────────────────────────────────────────────────────────────────────┐
  │ ● Intranät   Archived                                   4 entries     ···  │
  └────────────────────────────────────────────────────────────────────────────┘
```

- One section per client: the client name as a 15 px semibold heading, its projects in a card beneath (hairline border, radius 10, rows separated by hairlines, 40 px tall).
- A client without projects shows a single muted row `No projects yet` inside the card.
- Archived items carry a neutral `Pill` reading `Archived` and muted text. They are listed only with `Show archived` on (a small switch in the toolbar).
- `···` is an `IconButton` opening a small menu (`Popover` with `role="menu"`, arrow-key navigation):

  | On | Menu items |
  |----|-----------|
  | Client | Rename · Archive / Unarchive · Delete |
  | Project | Edit · Archive / Unarchive · Delete |

  `Delete` is in the danger colour and separated by a hairline.
- Empty state for the whole view: `EmptyState` with a folder icon — `No clients yet` / `Add a client, then add its projects.` and an `Add client` button.

### Operations

| Action | Interaction | Command |
|--------|-------------|---------|
| Add client | A new section appears at the top with its heading as a focused text input. Enter saves, Escape cancels, blur with empty text cancels | `create_client` |
| Rename client | The heading becomes a text input with the name selected | `rename_client` |
| Add project | A new row appears in the client's card: colour swatch button + focused name input. Enter saves, Escape cancels | `create_project` |
| Edit project | `Dialog` (380 px): Name, Client (`Select` of non-archived clients plus the current one), Colour (swatches) | `update_project` |
| Archive / Unarchive | Immediate | `set_*_archived` |
| Delete | `ConfirmDialog`: `Delete "Webshop"?` / `Delete` (danger) | `delete_*` |

- **Colour swatches** (`components/ColorSwatches.svelte`): the palette as 20 px circles in a row, the selected one with a ring; a `radiogroup` navigable with arrow keys. In the add-project row, the swatch button opens them in a `Popover`. There is no free colour input. A new project without a chosen colour sends `null` and the core assigns one.
- **Delete is always offered.** When the core answers `inUse`, show its message as an error toast (for example `Webshop is used by 12 time entries. Archive it instead.`). The rule stays in the core.
- **Inline errors:** `validation` and `conflict` errors from an inline editor or the edit dialog are shown directly under the field, and the editor stays open with the text intact. Everything else becomes a toast.
- Only one inline editor is active at a time; starting another cancels the first.
- After archiving with `Show archived` off, the item disappears; toast `Archived Webshop`, with an `Undo` action on the toast that unarchives it.

### Effects elsewhere

- If the project held in the Timer view's idle draft is archived or deleted, clear `draft.projectId` when the next snapshot no longer contains it.
- Renames show up in all existing entries, since entries reference ids.

## Activities view (`views/Activities.svelte`)

```
  Activities                                      Show archived ◯   [+ Add activity]

  Names are exported exactly as written. They must match the names in Tidig.

  ┌────────────────────────────────────────────────────────────────────────────┐
  │ Programmering   Default                               148 entries     ···  │
  │ Möte                                                   37 entries     ···  │
  │ Code review                                             0 entries     ···  │
  └────────────────────────────────────────────────────────────────────────────┘

  The default activity is preselected for new entries and is used in the export
  for entries without an activity.
```

- One card with a row per activity, in name order.
- The default activity carries an accent-tinted `Pill` reading `Default`.
- `···` menu: Rename · Make default (hidden on the default) · Archive / Unarchive · Delete.
- Add and rename work inline as for clients (`create_activity`, `rename_activity`).
- When no default is set (the default activity was deleted), the explanatory text gains a second sentence in the warning colour: `No default is set — the export will use "Programmering".`

## Tests

Rust
- `get_catalog` implementation: counts per project and activity are correct; `include_archived` is honoured; `default_activity_id` reflects the setting.
- JSON shape of `Catalog` and its nested structs.
- One pass-through test per write command family (client, project, activity) confirming the error `kind` for a duplicate name (`conflict`) and for deleting something in use (`inUse`).

Frontend
- The draft-clearing rule as a pure function: `(draft, snapshot.tree) → draft`.
- Add every command to the mock.

The naming, uniqueness and deletion rules themselves are covered in step 03 and are not re-tested here.

## Manual checks

1. Add client `Acme AB`, add project `Webshop` under it → both appear; the project picker in the Timer view offers it immediately.
2. Add `acme ab` → message under the field that a client with that name exists; the input keeps its text.
3. Rename `Webshop` to `Webbshop` → entries in the Timer view show the new name.
4. Track time on a project, then delete the project → toast explains it is in use. Archive it → it leaves the picker, the old entry still shows it; `Undo` on the toast brings it back.
5. Turn on `Show archived`, unarchive from the menu → back in the picker.
6. Move a project to another client through `Edit` → the list and existing entries reflect it.
7. Add activity `Code review`, make it the default → a new timer preselects it; the `Default` pill moved.
8. Names with `å ä ö` display correctly everywhere.
9. Everything above is doable with the keyboard alone, including the `···` menus and the swatches.
10. Both views look right in light and dark and at the minimum window width.

## Acceptance criteria

- [x] Every operation in the tables works and shows errors where specified.
- [x] The ten manual checks pass.
- [x] Listed tests pass; `make check` passes.
- [x] The palette exists in exactly one place (`stund-core`).

## Out of scope

Merging clients or projects, drag-and-drop reordering, free colour picking, importing a catalog, creating a project from inside the project picker.

## Build notes

Built 2026-12-09 on Linux; both views were exercised in headless Chromium against the mock, light and dark: adding a client and a project with a colour, renaming, the `···` menus by keyboard, the edit dialog, archive with `Undo`, `Show archived`, deleting, making an activity the default, deleting the default activity.

### Checked on a Mac (2026-12-09)

All ten manual checks pass in the real window on macOS 26.6 (Apple silicon), driven from inside the app: a temporary test hook ran scripts in the app's own webview against the real backend and took pictures of it. The hook was never committed.

- Check 1 and 8: clients and projects with `å ä ö` (`Åkes Bygg & Örnsköld`, `Löpande förvaltning`) are added and offered by the project picker at once.
- Check 2: `acme ab` gives `A client named "acme ab" already exists.` under the field, and the field keeps its text.
- Check 3: renaming `Webshop` to `Webbshop` shows on the entries in the Timer view.
- Check 4: deleting a project with entries gives `Webbshop is used by 3 time entries. Archive it instead.`; archiving removes it from the list, `Undo` on the toast brings it back.
- Check 5: with `Show archived` on, the project shows its `Archived` pill; `Unarchive` from the menu puts it back in the picker.
- Check 6: moving a project to another client through `Edit` updates the list and the existing entries.
- Check 7: failed at first, see "Fixed on the Mac" in step 08; passes now.
- Check 10: light, dark and the minimum window width.

VoiceOver has not been tried.

### Deviations

- **A client whose projects are all archived stays listed.** `get_catalog` builds its list from all clients and filters archived clients and projects itself, instead of using `project_tree(false)`, which leaves such a client out. That is right for the picker but not here: this view is where the client would get a new project. The row then reads `No projects yet`.
- **`ProjectChange` (core) derives `Serialize` / `Deserialize`** with camelCase keys, and a missing field means "unchanged". The edit dialog sends all three fields.
- **The palette** is `PROJECT_COLORS` in the core and reaches the frontend through `project_colors`. The mock, which has no core, repeats the twelve values; nothing in the app itself does.
- **Colour while adding a project.** The swatch button in the new row opens the palette in a popover with a `Done` button; until a colour is chosen the button shows a dashed ring and the core assigns the next colour.
- **Leaving an empty inline editor cancels it, leaving one with text keeps it open** (so a message under it stays readable). Moving the focus to the colour button or the palette does not count as leaving.
- **`Archived <name>` with `Undo`** is shown only when archived items are hidden; with `Show archived` on the item stays in place with its pill.
- **The draft-clearing rule is `pruneDraft(draft, snapshot)`** in `timerBuffer.ts` and also clears an activity that was archived or deleted, not only a project.
- **`ConfirmDialog` calls its handler before it closes**, so a caller may clear its own "what is being confirmed" state on close.
- **Both views reload the catalog whenever the snapshot changes.** Every mutation and every `data-changed` event refreshes the snapshot, so this covers "after each of their own mutations" and "when another process wrote" with one rule.
- New small components: `Switch`, `MenuButton` (a `Popover` with `role="menu"`, arrow keys, Home, End), `ColorSwatches`, `InlineNameField`. `Pill` has an `accent` variant.

