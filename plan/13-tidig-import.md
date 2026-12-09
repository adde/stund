# 13 — Import from Tidig

**Goal:** the clients, projects and activities in the app are brought in line with Tidig by pasting the JSON that Tidig's web page loads. The names then match Tidig exactly, which the export depends on.

**Depends on:** 03, 10.

Added after the original plan, on request. Tidig has no public API, so the app cannot fetch the lists itself. The user copies a response from the browser's network inspector and pastes it into the app.

## The documents

Tidig groups every list for display, `[{ "label": …, "options": [ … ] }]`, and repeats recent items in a group of their own. Two documents are pasted:

**Customers and activities**, one document for everything:

```json
{
  "articles": [ … ],
  "customers": [
    { "label": "Senaste", "options": [
      { "customerId": 802, "name": "Nordlys Energi AB", "aliases": [], "isActive": true, … }
    ] },
    { "label": "Övrigt", "options": [ … ] }
  ],
  "defaultActivities": [
    { "label": "Övrigt", "options": [ { "name": "Programmering" }, … ] }
  ],
  "employeeChildren": []
}
```

**Projects**, one document per customer:

```json
{
  "projects": [
    { "label": "Senaste", "options": [
      { "projectId": 4832, "customerId": 802, "name": "Kundportal - förvaltning",
        "requiresDescription": false, "inactive": false }
    ] },
    { "label": "Övrigt", "options": [ … ] }
  ],
  "operatingUnits": []
}
```

Only `customers`, `defaultActivities` and `projects` are read; a document may contain any of them. Everything else is ignored, including `articles` (the export always writes `Normal`) and `aliases`.

## Rules (`stund-core`, module `tidig`)

- **The import only adds and renames.** It never deletes, archives or unarchives, so an incomplete document cannot lose anything.
- **Tidig's ids are stored.** Migration 002 adds `tidig_id` to `clients` and `projects`, unique where set. A customer or project is matched by that id first, so one that is renamed in Tidig is renamed in the app and keeps its projects and entries.
- **Without a stored id, the match is by name**, without regard to case or to the amount of whitespace; for a project, among the projects of its client. This is how something typed by hand is adopted: it gets the Tidig id and Tidig's spelling.
- **Tidig's spelling is kept exactly**, apart from leading and trailing whitespace. Names typed in the app have runs of whitespace collapsed (step 03); imported names do not, because they have to equal Tidig's.
- **No match:** a new client or project, unless it is inactive in Tidig (`isActive: false`, `inactive: true`), in which case it is skipped. New projects take the next colours of the palette.
- **A project's client** is the client with the project's `customerId`. If there is none, the project is skipped with the advice to import the customers first.
- **Activities** have no id in Tidig and are matched by name only. The default activity is not changed.
- **Skipped, with a reason shown to the user:** an empty name or one over 100 characters; a second customer with the name of another; a rename onto a name that another client (or another project of the client) already has; a project that Tidig lists under another customer than the app does.
- **Reported, not acted on:** clients that have a Tidig id and are not in the document's customers; projects that have a Tidig id and are not among the projects the document lists for their customer.
- One transaction. `preview_tidig_import(text)` computes the same report without writing.

Text that is not JSON, or JSON without any of the three lists, is a validation error with a message that says what to copy.

## Commands (`commands/tidig.rs`)

| Command | Arguments | Core call |
|---------|-----------|-----------|
| `tidig_preview` | `text: String` | `preview_tidig_import(&text)` |
| `tidig_import` | `text: String` | `import_tidig(&text)` |

Both return the report: `newClients`, `renamedClients`, `unchangedClients`, the same three for projects and activities, `skipped`, `missingClients`, `missingProjects`.

## The dialog

`Import from Tidig…` in the toolbar of the Projects and the Activities view opens a dialog with one text area. After each change of the text the backend is asked for a preview:

- one line per kind in the document, e.g. `Clients: 258 new, 2 renamed, 3 already here`;
- a scrolling list of everything that will be added or renamed;
- a warning card `Not imported` with each skipped name and its reason;
- a line naming what was imported earlier and is no longer in Tidig's list.

An unreadable document shows the core's message under the text area. `Import` is enabled when there is something to add or rename; afterwards a toast says what was done, e.g. `Imported 258 clients and 10 activities`.

## The Projects view with many clients

An import leaves a few hundred clients, most without projects. From nine clients on, the view has a filter field (matches client names, and project names of the other clients) and a switch `Only clients with projects`. The project picker is unaffected: it lists only clients that have projects.

## Tests

- Core, `tests/tidig.rs`: reading both documents, the error messages, first import, importing twice, adoption by name, renames by id, collisions, inactive and unstorable names, exact spelling, the missing lists, archived clients, customers and projects in one document, the JSON shape of the report.
- Core, `db.rs`: a version 1 database is upgraded, keeps its clients and is backed up.
- Commands: preview writes nothing; unreadable text is a validation error.
- Frontend: the wording (`tidigText.test.ts`) and the list filter (`tree.test.ts`).

No test or fixture contains real customer names.

## Manual checks

1. Paste the customers document → the preview lists the clients and activities; `Import` adds them; the toast says how many.
2. Paste it again → `There is nothing new to import.`
3. Paste a customer's projects → they appear under that client and in the project picker.
4. Paste projects of a customer that is not in the app → all are listed under `Not imported`.
5. Paste half a document → the message under the text area; `Import` is disabled.
6. With a few hundred clients, the filter and the switch make the Projects view usable.

## Out of scope

Fetching from Tidig, articles other than `Normal`, removing what has left Tidig, moving a project to another client, an import in the CLI.

## Build notes

Built 2026-12-09 on the Mac. Manual checks 1, 3, 5 and 6 were done in the real window with documents of invented names in the size of a real one (258 customers), driven by the temporary test hook described in step 12; pasting was simulated by setting the text of the field. Checks 2 and 4 are covered by tests only. The preview of 258 customers is immediate.

- The mock backend imports roughly (adds new names, renames nothing); it exists to look at the dialog in a browser.
- The database goes to version 2. An existing database is backed up as `stund.sqlite3.bak-v1` first, as step 02 specifies.
