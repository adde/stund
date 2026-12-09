//! The catalog: clients, projects and activities, and the rules for their names.

use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::db::{Db, SQL_NOW};
use crate::error::{Error, Result};
use crate::model::{Activity, Client, ClientWithProjects, Project};
use crate::settings::DEFAULT_ACTIVITY_ID;

/// Colours handed out to new projects, in order.
pub const PROJECT_COLORS: [&str; 12] = [
    "#3B82F6", "#EF4444", "#10B981", "#F59E0B", "#8B5CF6", "#EC4899", "#14B8A6", "#F97316",
    "#6366F1", "#84CC16", "#06B6D4", "#A855F7",
];

/// Longest allowed name, in characters.
pub(crate) const MAX_NAME_CHARS: usize = 100;

/// Fields of a project to change. Any `None` field is left unchanged.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectChange {
    pub client_id: Option<i64>,
    pub name: Option<String>,
    pub color: Option<String>,
}

/// Cleans up a name typed by the user: trims it and collapses runs of
/// whitespace to one space. Case and characters are never changed, because
/// names must match Tidig exactly. `what` starts the error message, e.g.
/// `"Client"`.
pub fn normalize_name(input: &str, what: &str) -> Result<String> {
    let name = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(Error::validation(format!("{what} name cannot be empty.")));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(Error::validation(format!(
            "{what} name cannot be longer than {MAX_NAME_CHARS} characters."
        )));
    }
    Ok(name)
}

/// Checks a colour typed by the user and returns it upper-cased.
fn normalize_color(input: &str) -> Result<String> {
    let valid = input.len() == 7
        && input.starts_with('#')
        && input[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if valid {
        Ok(input.to_ascii_uppercase())
    } else {
        Err(Error::validation("Colour must look like #3B82F6."))
    }
}

/// Whether two names are the same apart from case. `to_lowercase` handles
/// å, ä and ö, which SQLite's `NOCASE` collation does not.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Sorts by name without regard to case (plain lowercase ordering, no locale
/// collation), with the exact name and the id as tie-breakers.
fn sort_by_name<T>(items: &mut [T], name: impl Fn(&T) -> &str, id: impl Fn(&T) -> i64) {
    items.sort_by(|a, b| {
        (name(a).to_lowercase(), name(a), id(a)).cmp(&(name(b).to_lowercase(), name(b), id(b)))
    });
}

/// "1 time entry" / "12 time entries".
fn entry_count_text(count: i64) -> String {
    if count == 1 {
        "1 time entry".to_owned()
    } else {
        format!("{count} time entries")
    }
}

fn client_from_row(row: &Row<'_>) -> rusqlite::Result<Client> {
    Ok(Client {
        id: row.get("id")?,
        name: row.get("name")?,
        archived: row.get("archived")?,
    })
}

fn project_from_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get("id")?,
        client_id: row.get("client_id")?,
        name: row.get("name")?,
        color: row.get("color")?,
        archived: row.get("archived")?,
    })
}

fn activity_from_row(row: &Row<'_>) -> rusqlite::Result<Activity> {
    Ok(Activity {
        id: row.get("id")?,
        name: row.get("name")?,
        archived: row.get("archived")?,
    })
}

// ---------------------------------------------------------------------------
// Clients
// ---------------------------------------------------------------------------

impl Db {
    pub fn create_client(&self, name: &str) -> Result<Client> {
        let name = normalize_name(name, "Client")?;
        self.ensure_client_name_free(&name, None)?;
        self.conn.execute(
            &format!("INSERT INTO clients (name, created_at) VALUES (?1, {SQL_NOW})"),
            [&name],
        )?;
        self.get_client(self.conn.last_insert_rowid())
    }

    pub fn rename_client(&self, id: i64, name: &str) -> Result<Client> {
        self.get_client(id)?;
        let name = normalize_name(name, "Client")?;
        self.ensure_client_name_free(&name, Some(id))?;
        self.conn.execute(
            "UPDATE clients SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        self.get_client(id)
    }

    pub fn set_client_archived(&self, id: i64, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE clients SET archived = ?1 WHERE id = ?2",
            params![archived, id],
        )?;
        found(changed, "client", id)
    }

    /// Deletes a client that has no projects.
    pub fn delete_client(&self, id: i64) -> Result<()> {
        let client = self.get_client(id)?;
        let projects: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE client_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        if projects > 0 {
            return Err(Error::InUse(format!(
                "{} still has projects. Delete or move them first, or archive the client.",
                client.name
            )));
        }
        self.conn
            .execute("DELETE FROM clients WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn get_client(&self, id: i64) -> Result<Client> {
        self.conn
            .query_row(
                "SELECT id, name, archived FROM clients WHERE id = ?1",
                [id],
                client_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound {
                entity: "client",
                id,
            })
    }

    /// Clients sorted by name, case-insensitively.
    pub fn list_clients(&self, include_archived: bool) -> Result<Vec<Client>> {
        let mut clients = self
            .conn
            .prepare("SELECT id, name, archived FROM clients WHERE archived = 0 OR ?1")?
            .query_map([include_archived], client_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        sort_by_name(&mut clients, |c| &c.name, |c| c.id);
        Ok(clients)
    }

    fn ensure_client_name_free(&self, name: &str, except_id: Option<i64>) -> Result<()> {
        let taken = self
            .list_clients(true)?
            .iter()
            .any(|c| Some(c.id) != except_id && same_name(&c.name, name));
        if taken {
            return Err(Error::Conflict(format!(
                "A client named \"{name}\" already exists."
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

impl Db {
    /// Creates a project under a client. Without a colour, the next one from
    /// [`PROJECT_COLORS`] is used.
    pub fn create_project(
        &self,
        client_id: i64,
        name: &str,
        color: Option<&str>,
    ) -> Result<Project> {
        let client = self.get_client(client_id)?;
        let name = normalize_name(name, "Project")?;
        let color = match color {
            Some(color) => normalize_color(color)?,
            None => {
                let existing: i64 =
                    self.conn
                        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;
                PROJECT_COLORS[existing as usize % PROJECT_COLORS.len()].to_owned()
            }
        };
        self.ensure_project_name_free(&client, &name, None)?;
        self.conn.execute(
            &format!(
                "INSERT INTO projects (client_id, name, color, created_at)
                 VALUES (?1, ?2, ?3, {SQL_NOW})"
            ),
            params![client_id, name, color],
        )?;
        self.get_project(self.conn.last_insert_rowid())
    }

    /// Any `None` field is left unchanged. Moving to another client re-checks
    /// uniqueness there.
    pub fn update_project(&self, id: i64, change: ProjectChange) -> Result<Project> {
        let current = self.get_project(id)?;
        let client = self.get_client(change.client_id.unwrap_or(current.client_id))?;
        let name = match &change.name {
            Some(name) => normalize_name(name, "Project")?,
            None => current.name,
        };
        let color = match &change.color {
            Some(color) => normalize_color(color)?,
            None => current.color,
        };
        self.ensure_project_name_free(&client, &name, Some(id))?;
        self.conn.execute(
            "UPDATE projects SET client_id = ?1, name = ?2, color = ?3 WHERE id = ?4",
            params![client.id, name, color, id],
        )?;
        self.get_project(id)
    }

    pub fn set_project_archived(&self, id: i64, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE projects SET archived = ?1 WHERE id = ?2",
            params![archived, id],
        )?;
        found(changed, "project", id)
    }

    /// Deletes a project that no time entry references.
    pub fn delete_project(&self, id: i64) -> Result<()> {
        let project = self.get_project(id)?;
        let entries = self.project_entry_count(id)?;
        if entries > 0 {
            return Err(Error::InUse(format!(
                "{} is used by {}. Archive it instead.",
                project.name,
                entry_count_text(entries)
            )));
        }
        self.conn
            .execute("DELETE FROM projects WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn get_project(&self, id: i64) -> Result<Project> {
        self.conn
            .query_row(
                "SELECT id, client_id, name, color, archived FROM projects WHERE id = ?1",
                [id],
                project_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound {
                entity: "project",
                id,
            })
    }

    /// Clients with their projects. Sorted by client name, then project name,
    /// both case-insensitively. With `include_archived == false`, archived
    /// clients and archived projects are left out, and so are clients that end
    /// up with no projects *because of the filter*. Clients that simply have no
    /// projects yet are kept (the management screen needs them).
    pub fn project_tree(&self, include_archived: bool) -> Result<Vec<ClientWithProjects>> {
        let mut projects = self
            .conn
            .prepare("SELECT id, client_id, name, color, archived FROM projects")?
            .query_map([], project_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        sort_by_name(&mut projects, |p| &p.name, |p| p.id);

        let mut tree = Vec::new();
        for client in self.list_clients(include_archived)? {
            let all: Vec<&Project> = projects
                .iter()
                .filter(|p| p.client_id == client.id)
                .collect();
            let visible: Vec<Project> = all
                .iter()
                .filter(|p| include_archived || !p.archived)
                .map(|p| (*p).clone())
                .collect();
            if visible.is_empty() && !all.is_empty() {
                continue;
            }
            tree.push(ClientWithProjects {
                client,
                projects: visible,
            });
        }
        Ok(tree)
    }

    /// Number of time entries that reference the project.
    pub fn project_entry_count(&self, id: i64) -> Result<i64> {
        self.get_project(id)?;
        let count = self.conn.query_row(
            "SELECT COUNT(*) FROM time_entries WHERE project_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    fn ensure_project_name_free(
        &self,
        client: &Client,
        name: &str,
        except_id: Option<i64>,
    ) -> Result<()> {
        let siblings = self
            .conn
            .prepare("SELECT id, name FROM projects WHERE client_id = ?1")?
            .query_map([client.id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let taken = siblings
            .iter()
            .any(|(id, sibling)| Some(*id) != except_id && same_name(sibling, name));
        if taken {
            return Err(Error::Conflict(format!(
                "{} already has a project named \"{name}\".",
                client.name
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Activities
// ---------------------------------------------------------------------------

impl Db {
    pub fn create_activity(&self, name: &str) -> Result<Activity> {
        let name = normalize_name(name, "Activity")?;
        self.ensure_activity_name_free(&name, None)?;
        self.conn.execute(
            &format!("INSERT INTO activities (name, created_at) VALUES (?1, {SQL_NOW})"),
            [&name],
        )?;
        self.get_activity(self.conn.last_insert_rowid())
    }

    pub fn rename_activity(&self, id: i64, name: &str) -> Result<Activity> {
        self.get_activity(id)?;
        let name = normalize_name(name, "Activity")?;
        self.ensure_activity_name_free(&name, Some(id))?;
        self.conn.execute(
            "UPDATE activities SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        self.get_activity(id)
    }

    pub fn set_activity_archived(&self, id: i64, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE activities SET archived = ?1 WHERE id = ?2",
            params![archived, id],
        )?;
        found(changed, "activity", id)
    }

    /// Deletes an activity that no time entry references. If it was the
    /// default activity, the setting is removed with it.
    pub fn delete_activity(&self, id: i64) -> Result<()> {
        let activity = self.get_activity(id)?;
        let entries = self.activity_entry_count(id)?;
        if entries > 0 {
            return Err(Error::InUse(format!(
                "{} is used by {}. Archive it instead.",
                activity.name,
                entry_count_text(entries)
            )));
        }
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM settings WHERE key = ?1 AND value = ?2",
            params![DEFAULT_ACTIVITY_ID, id.to_string()],
        )?;
        tx.execute("DELETE FROM activities WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_activity(&self, id: i64) -> Result<Activity> {
        self.conn
            .query_row(
                "SELECT id, name, archived FROM activities WHERE id = ?1",
                [id],
                activity_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound {
                entity: "activity",
                id,
            })
    }

    /// Activities sorted by name, case-insensitively.
    pub fn list_activities(&self, include_archived: bool) -> Result<Vec<Activity>> {
        let mut activities = self
            .conn
            .prepare("SELECT id, name, archived FROM activities WHERE archived = 0 OR ?1")?
            .query_map([include_archived], activity_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        sort_by_name(&mut activities, |a| &a.name, |a| a.id);
        Ok(activities)
    }

    /// Number of time entries that reference the activity.
    pub fn activity_entry_count(&self, id: i64) -> Result<i64> {
        self.get_activity(id)?;
        let count = self.conn.query_row(
            "SELECT COUNT(*) FROM time_entries WHERE activity_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    /// The activity preselected for new entries and exported for entries that
    /// have none. `None` when the setting is missing or points at a row that
    /// no longer exists. An archived activity is still returned.
    pub fn default_activity(&self) -> Result<Option<Activity>> {
        let Some(id) = self
            .get_setting(DEFAULT_ACTIVITY_ID)?
            .and_then(|value| value.parse::<i64>().ok())
        else {
            return Ok(None);
        };
        match self.get_activity(id) {
            Ok(activity) => Ok(Some(activity)),
            Err(Error::NotFound { .. }) => Ok(None),
            Err(other) => Err(other),
        }
    }

    pub fn set_default_activity(&self, id: i64) -> Result<()> {
        self.get_activity(id)?;
        self.set_setting(DEFAULT_ACTIVITY_ID, &id.to_string())
    }

    fn ensure_activity_name_free(&self, name: &str, except_id: Option<i64>) -> Result<()> {
        let taken = self
            .list_activities(true)?
            .iter()
            .any(|a| Some(a.id) != except_id && same_name(&a.name, name));
        if taken {
            return Err(Error::Conflict(format!(
                "An activity named \"{name}\" already exists."
            )));
        }
        Ok(())
    }
}

/// Turns "no row was updated" into `NotFound`.
fn found(changed_rows: usize, entity: &'static str, id: i64) -> Result<()> {
    if changed_rows == 0 {
        Err(Error::NotFound { entity, id })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().unwrap()
    }

    /// Inserts a finished entry with raw SQL; the entry API is a later module.
    fn insert_entry(db: &Db, project_id: Option<i64>, activity_id: Option<i64>) {
        db.conn
            .execute(
                "INSERT INTO time_entries
                     (project_id, activity_id, start_ts, end_ts, created_at, updated_at)
                 VALUES (?1, ?2, 100, 200, 0, 0)",
                params![project_id, activity_id],
            )
            .unwrap();
    }

    fn assert_validation<T: std::fmt::Debug>(result: Result<T>, expected: &str) {
        match result {
            Err(Error::Validation(message)) => assert_eq!(message, expected),
            other => panic!("expected Validation({expected:?}), got {other:?}"),
        }
    }

    fn assert_conflict<T: std::fmt::Debug>(result: Result<T>, expected: &str) {
        match result {
            Err(Error::Conflict(message)) => assert_eq!(message, expected),
            other => panic!("expected Conflict({expected:?}), got {other:?}"),
        }
    }

    fn assert_in_use<T: std::fmt::Debug>(result: Result<T>, expected: &str) {
        match result {
            Err(Error::InUse(message)) => assert_eq!(message, expected),
            other => panic!("expected InUse({expected:?}), got {other:?}"),
        }
    }

    fn assert_not_found<T: std::fmt::Debug>(result: Result<T>, entity: &str, id: i64) {
        match result {
            Err(Error::NotFound {
                entity: found_entity,
                id: found_id,
            }) => assert_eq!((found_entity, found_id), (entity, id)),
            other => panic!("expected NotFound({entity} {id}), got {other:?}"),
        }
    }

    // --- Names -------------------------------------------------------------

    #[test]
    fn names_are_trimmed_and_whitespace_is_collapsed() {
        let db = db();
        let client = db.create_client("  Acme   AB \n").unwrap();
        assert_eq!(client.name, "Acme AB");
        assert_eq!(normalize_name("a\t\tb\r\nc", "Client").unwrap(), "a b c");
    }

    #[test]
    fn empty_and_too_long_names_are_rejected() {
        let db = db();
        assert_validation(db.create_client(""), "Client name cannot be empty.");
        assert_validation(db.create_client(" \t\n "), "Client name cannot be empty.");
        assert_validation(db.create_activity("  "), "Activity name cannot be empty.");
        assert_validation(
            db.create_client(&"x".repeat(101)),
            "Client name cannot be longer than 100 characters.",
        );

        // The limit counts characters, not bytes.
        let hundred = "ö".repeat(100);
        assert_eq!(db.create_client(&hundred).unwrap().name, hundred);
    }

    #[test]
    fn names_are_unique_without_regard_to_case() {
        let db = db();
        assert_conflict(
            db.create_activity("MÖTE"),
            "An activity named \"MÖTE\" already exists.",
        );

        db.create_client("Acme AB").unwrap();
        assert_conflict(
            db.create_client("acme ab"),
            "A client named \"acme ab\" already exists.",
        );
    }

    #[test]
    fn archived_items_still_reserve_their_name() {
        let db = db();
        let client = db.create_client("Acme AB").unwrap();
        db.set_client_archived(client.id, true).unwrap();
        assert!(matches!(
            db.create_client("ACME AB"),
            Err(Error::Conflict(_))
        ));
    }

    #[test]
    fn an_item_can_be_renamed_to_another_capitalisation_of_itself() {
        let db = db();
        let client = db.create_client("Acme AB").unwrap();
        assert_eq!(
            db.rename_client(client.id, "ACME AB").unwrap().name,
            "ACME AB"
        );

        let other = db.create_client("Beta").unwrap();
        assert_conflict(
            db.rename_client(other.id, "acme ab"),
            "A client named \"acme ab\" already exists.",
        );

        let activity = db.create_activity("Design").unwrap();
        assert_eq!(
            db.rename_activity(activity.id, "DESIGN").unwrap().name,
            "DESIGN"
        );
        assert_conflict(
            db.rename_activity(activity.id, "möte"),
            "An activity named \"möte\" already exists.",
        );
    }

    #[test]
    fn project_names_are_unique_within_their_client() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        let beta = db.create_client("Beta AB").unwrap();
        db.create_project(acme.id, "Webshop", None).unwrap();
        db.create_project(beta.id, "Webshop", None).unwrap();
        assert_conflict(
            db.create_project(acme.id, "webshop", None),
            "Acme AB already has a project named \"webshop\".",
        );
    }

    // --- Clients and projects ----------------------------------------------

    #[test]
    fn a_client_with_projects_cannot_be_deleted() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        let project = db.create_project(acme.id, "Webshop", None).unwrap();
        assert_in_use(
            db.delete_client(acme.id),
            "Acme AB still has projects. Delete or move them first, or archive the client.",
        );

        db.delete_project(project.id).unwrap();
        db.delete_client(acme.id).unwrap();
        assert_not_found(db.get_client(acme.id), "client", acme.id);
    }

    #[test]
    fn a_project_with_entries_cannot_be_deleted() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        let project = db.create_project(acme.id, "Webshop", None).unwrap();
        insert_entry(&db, Some(project.id), None);
        assert_eq!(db.project_entry_count(project.id).unwrap(), 1);
        assert_in_use(
            db.delete_project(project.id),
            "Webshop is used by 1 time entry. Archive it instead.",
        );

        insert_entry(&db, Some(project.id), None);
        assert_in_use(
            db.delete_project(project.id),
            "Webshop is used by 2 time entries. Archive it instead.",
        );
    }

    #[test]
    fn a_project_can_move_to_a_client_without_that_name() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        let beta = db.create_client("Beta AB").unwrap();
        let gamma = db.create_client("Gamma AB").unwrap();
        let webshop = db.create_project(acme.id, "Webshop", None).unwrap();
        db.create_project(beta.id, "WEBSHOP", None).unwrap();

        let to_beta = ProjectChange {
            client_id: Some(beta.id),
            ..ProjectChange::default()
        };
        assert_conflict(
            db.update_project(webshop.id, to_beta),
            "Beta AB already has a project named \"Webshop\".",
        );

        let to_gamma = ProjectChange {
            client_id: Some(gamma.id),
            ..ProjectChange::default()
        };
        let moved = db.update_project(webshop.id, to_gamma).unwrap();
        assert_eq!(moved.client_id, gamma.id);
        assert_eq!(
            (moved.name.as_str(), &moved.color),
            ("Webshop", &webshop.color)
        );

        let tree = db.project_tree(true).unwrap();
        assert!(tree[0].projects.is_empty());
        assert_eq!(tree[2].client.name, "Gamma AB");
        assert_eq!(tree[2].projects, [moved]);
    }

    #[test]
    fn update_project_changes_only_the_given_fields() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        let project = db.create_project(acme.id, "Webshop", None).unwrap();

        let renamed = db
            .update_project(
                project.id,
                ProjectChange {
                    name: Some("  Web   shop ".to_owned()),
                    ..ProjectChange::default()
                },
            )
            .unwrap();
        assert_eq!(renamed.name, "Web shop");
        assert_eq!(renamed.color, project.color);

        let recoloured = db
            .update_project(
                project.id,
                ProjectChange {
                    color: Some("#abcdef".to_owned()),
                    ..ProjectChange::default()
                },
            )
            .unwrap();
        assert_eq!(recoloured.name, "Web shop");
        assert_eq!(recoloured.color, "#ABCDEF");

        let unknown_client = ProjectChange {
            client_id: Some(999),
            ..ProjectChange::default()
        };
        assert_not_found(db.update_project(project.id, unknown_client), "client", 999);
    }

    #[test]
    fn project_tree_hides_archived_items_unless_asked() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        let beta = db.create_client("Beta AB").unwrap();
        let gamma = db.create_client("Gamma AB").unwrap();
        let empty = db.create_client("Empty AB").unwrap();

        let webshop = db.create_project(acme.id, "Webshop", None).unwrap();
        let old = db.create_project(acme.id, "Old site", None).unwrap();
        db.set_project_archived(old.id, true).unwrap();

        // An archived client hides its projects without archiving them.
        let beta_project = db.create_project(beta.id, "Intranät", None).unwrap();
        db.set_client_archived(beta.id, true).unwrap();
        assert!(!db.get_project(beta_project.id).unwrap().archived);

        // A client whose only project is archived disappears from pickers.
        let gamma_project = db.create_project(gamma.id, "Legacy", None).unwrap();
        db.set_project_archived(gamma_project.id, true).unwrap();

        let visible = db.project_tree(false).unwrap();
        let names: Vec<&str> = visible.iter().map(|c| c.client.name.as_str()).collect();
        assert_eq!(names, ["Acme AB", "Empty AB"]);
        assert_eq!(visible[0].projects, [webshop]);
        assert!(visible[1].projects.is_empty());
        assert_eq!(visible[1].client.id, empty.id);

        let everything = db.project_tree(true).unwrap();
        let names: Vec<&str> = everything.iter().map(|c| c.client.name.as_str()).collect();
        assert_eq!(names, ["Acme AB", "Beta AB", "Empty AB", "Gamma AB"]);
        let acme_projects: Vec<&str> = everything[0]
            .projects
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(acme_projects, ["Old site", "Webshop"]);
        assert_eq!(everything[1].projects.len(), 1);
        assert_eq!(everything[3].projects.len(), 1);

        db.set_project_archived(old.id, false).unwrap();
        assert_eq!(db.project_tree(false).unwrap()[0].projects.len(), 2);
    }

    #[test]
    fn lists_are_sorted_by_lowercase_name() {
        let db = db();
        for name in ["beta", "Alpha", "Åre"] {
            db.create_client(name).unwrap();
        }
        let names: Vec<String> = db
            .list_clients(false)
            .unwrap()
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["Alpha", "beta", "Åre"]);

        let tree_names: Vec<String> = db
            .project_tree(false)
            .unwrap()
            .into_iter()
            .map(|c| c.client.name)
            .collect();
        assert_eq!(tree_names, names);
    }

    #[test]
    fn list_clients_can_leave_out_archived_ones() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        db.create_client("Beta AB").unwrap();
        db.set_client_archived(acme.id, true).unwrap();
        assert_eq!(db.list_clients(false).unwrap().len(), 1);
        assert_eq!(db.list_clients(true).unwrap().len(), 2);
        assert!(db.get_client(acme.id).unwrap().archived);
    }

    #[test]
    fn colours_are_assigned_validated_and_upper_cased() {
        let db = db();
        let acme = db.create_client("Acme AB").unwrap();
        for index in 0..13 {
            let project = db
                .create_project(acme.id, &format!("Project {index}"), None)
                .unwrap();
            assert_eq!(project.color, PROJECT_COLORS[index % 12]);
        }

        let custom = db
            .create_project(acme.id, "Custom", Some("#abcdef"))
            .unwrap();
        assert_eq!(custom.color, "#ABCDEF");
        for bad in ["blue", "#abcde", "#abcdefg", "abcdef0", "#abcdeg", "#åbcde"] {
            assert_validation(
                db.create_project(acme.id, "Bad", Some(bad)),
                "Colour must look like #3B82F6.",
            );
        }
    }

    #[test]
    fn unknown_ids_are_not_found() {
        let db = db();
        assert_not_found(db.get_client(7), "client", 7);
        assert_not_found(db.rename_client(7, "x"), "client", 7);
        assert_not_found(db.set_client_archived(7, true), "client", 7);
        assert_not_found(db.delete_client(7), "client", 7);
        assert_not_found(db.create_project(7, "x", None), "client", 7);
        assert_not_found(db.get_project(7), "project", 7);
        assert_not_found(db.update_project(7, ProjectChange::default()), "project", 7);
        assert_not_found(db.set_project_archived(7, true), "project", 7);
        assert_not_found(db.delete_project(7), "project", 7);
        assert_not_found(db.project_entry_count(7), "project", 7);
        assert_not_found(db.rename_activity(7, "x"), "activity", 7);
        assert_not_found(db.set_activity_archived(7, true), "activity", 7);
        assert_not_found(db.delete_activity(7), "activity", 7);
        assert_not_found(db.activity_entry_count(7), "activity", 7);
    }

    // --- Serialisation -----------------------------------------------------

    #[test]
    fn a_project_serialises_with_camel_case_keys() {
        let project = Project {
            id: 3,
            client_id: 1,
            name: "Webshop".to_owned(),
            color: "#3B82F6".to_owned(),
            archived: false,
        };
        let json = serde_json::to_value(&project).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": 3,
                "clientId": 1,
                "name": "Webshop",
                "color": "#3B82F6",
                "archived": false,
            })
        );
        assert_eq!(serde_json::from_value::<Project>(json).unwrap(), project);
    }

    #[test]
    fn a_project_change_reads_missing_fields_as_unchanged() {
        let change: ProjectChange =
            serde_json::from_value(serde_json::json!({ "clientId": 4, "name": "Webbshop" }))
                .unwrap();
        assert_eq!(
            change,
            ProjectChange {
                client_id: Some(4),
                name: Some("Webbshop".to_owned()),
                color: None,
            }
        );
        let nothing: ProjectChange = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(nothing, ProjectChange::default());
    }

    // --- Activities --------------------------------------------------------

    #[test]
    fn the_seeded_default_activity_is_programmering() {
        let db = db();
        assert_eq!(
            db.default_activity().unwrap().unwrap().name,
            "Programmering"
        );
        let names: Vec<String> = db
            .list_activities(false)
            .unwrap()
            .into_iter()
            .map(|a| a.name)
            .collect();
        assert_eq!(names, ["Möte", "Programmering"]);
    }

    #[test]
    fn the_default_activity_can_be_changed() {
        let db = db();
        let design = db.create_activity("Design").unwrap();
        db.set_default_activity(design.id).unwrap();
        assert_eq!(db.default_activity().unwrap(), Some(design));
        assert_not_found(db.set_default_activity(999), "activity", 999);
    }

    #[test]
    fn deleting_the_default_activity_removes_the_setting() {
        let db = db();
        let default = db.default_activity().unwrap().unwrap();
        db.delete_activity(default.id).unwrap();
        assert_eq!(db.default_activity().unwrap(), None);
        assert_eq!(db.get_setting(DEFAULT_ACTIVITY_ID).unwrap(), None);
    }

    #[test]
    fn deleting_another_activity_keeps_the_default() {
        let db = db();
        let design = db.create_activity("Design").unwrap();
        db.delete_activity(design.id).unwrap();
        assert_eq!(
            db.default_activity().unwrap().unwrap().name,
            "Programmering"
        );
    }

    #[test]
    fn archiving_the_default_activity_keeps_the_setting() {
        let db = db();
        let default = db.default_activity().unwrap().unwrap();
        db.set_activity_archived(default.id, true).unwrap();
        let still_default = db.default_activity().unwrap().unwrap();
        assert_eq!(still_default.id, default.id);
        assert!(still_default.archived);
        assert_eq!(db.list_activities(false).unwrap().len(), 1);
        assert_eq!(db.list_activities(true).unwrap().len(), 2);
    }

    #[test]
    fn a_dangling_default_activity_setting_reads_as_none() {
        let db = db();
        db.set_setting(DEFAULT_ACTIVITY_ID, "999").unwrap();
        assert_eq!(db.default_activity().unwrap(), None);
        db.set_setting(DEFAULT_ACTIVITY_ID, "not a number").unwrap();
        assert_eq!(db.default_activity().unwrap(), None);
    }

    #[test]
    fn an_activity_with_entries_cannot_be_deleted() {
        let db = db();
        let design = db.create_activity("Design").unwrap();
        insert_entry(&db, None, Some(design.id));
        assert_eq!(db.activity_entry_count(design.id).unwrap(), 1);
        assert_in_use(
            db.delete_activity(design.id),
            "Design is used by 1 time entry. Archive it instead.",
        );
    }
}
