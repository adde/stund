//! Commands behind the Projects and Activities views. The writes pass
//! straight through to the core function of the same name; naming,
//! uniqueness and deletion rules are the core's.

use stund_core::{Db, PROJECT_COLORS, ProjectChange};

use crate::dto::{Catalog, CatalogActivity, CatalogClient, CatalogProject};
use crate::error::CommandError;

/// Clients with their projects, and the activities, each with the number of
/// entries that use it.
///
/// Unlike the project picker, this list keeps a client whose projects are all
/// archived: it is where such a client is given a new project.
pub fn get_catalog_impl(db: &Db, include_archived: bool) -> Result<Catalog, CommandError> {
    let everything = db.project_tree(true)?;
    let mut clients = Vec::new();
    for group in everything {
        if group.client.archived && !include_archived {
            continue;
        }
        let mut projects = Vec::new();
        for project in group.projects {
            if project.archived && !include_archived {
                continue;
            }
            let entry_count = db.project_entry_count(project.id)?;
            projects.push(CatalogProject {
                project,
                entry_count,
            });
        }
        clients.push(CatalogClient {
            client: group.client,
            projects,
        });
    }

    let mut activities = Vec::new();
    for activity in db.list_activities(include_archived)? {
        let entry_count = db.activity_entry_count(activity.id)?;
        activities.push(CatalogActivity {
            activity,
            entry_count,
        });
    }

    Ok(Catalog {
        clients,
        activities,
        default_activity_id: db.default_activity()?.map(|activity| activity.id),
    })
}

/// The palette offered for projects. It exists in one place: `stund-core`.
pub fn project_colors_impl() -> Vec<String> {
    PROJECT_COLORS
        .iter()
        .map(|color| (*color).to_owned())
        .collect()
}

pub fn create_client_impl(db: &Db, name: &str) -> Result<(), CommandError> {
    db.create_client(name)?;
    Ok(())
}

pub fn rename_client_impl(db: &Db, id: i64, name: &str) -> Result<(), CommandError> {
    db.rename_client(id, name)?;
    Ok(())
}

pub fn set_client_archived_impl(db: &Db, id: i64, archived: bool) -> Result<(), CommandError> {
    Ok(db.set_client_archived(id, archived)?)
}

pub fn delete_client_impl(db: &Db, id: i64) -> Result<(), CommandError> {
    Ok(db.delete_client(id)?)
}

pub fn create_project_impl(
    db: &Db,
    client_id: i64,
    name: &str,
    color: Option<&str>,
) -> Result<(), CommandError> {
    db.create_project(client_id, name, color)?;
    Ok(())
}

pub fn update_project_impl(db: &Db, id: i64, change: ProjectChange) -> Result<(), CommandError> {
    db.update_project(id, change)?;
    Ok(())
}

pub fn set_project_archived_impl(db: &Db, id: i64, archived: bool) -> Result<(), CommandError> {
    Ok(db.set_project_archived(id, archived)?)
}

pub fn delete_project_impl(db: &Db, id: i64) -> Result<(), CommandError> {
    Ok(db.delete_project(id)?)
}

pub fn create_activity_impl(db: &Db, name: &str) -> Result<(), CommandError> {
    db.create_activity(name)?;
    Ok(())
}

pub fn rename_activity_impl(db: &Db, id: i64, name: &str) -> Result<(), CommandError> {
    db.rename_activity(id, name)?;
    Ok(())
}

pub fn set_activity_archived_impl(db: &Db, id: i64, archived: bool) -> Result<(), CommandError> {
    Ok(db.set_activity_archived(id, archived)?)
}

pub fn delete_activity_impl(db: &Db, id: i64) -> Result<(), CommandError> {
    Ok(db.delete_activity(id)?)
}

pub fn set_default_activity_impl(db: &Db, id: i64) -> Result<(), CommandError> {
    Ok(db.set_default_activity(id)?)
}

#[cfg(feature = "gui")]
pub mod cmd {
    use stund_core::ProjectChange;
    use tauri::State;

    use crate::dto::Catalog;
    use crate::error::CommandError;
    use crate::state::AppState;

    type Done = Result<(), CommandError>;

    #[tauri::command]
    pub fn get_catalog(
        state: State<AppState>,
        include_archived: bool,
    ) -> Result<Catalog, CommandError> {
        super::get_catalog_impl(&*state.db()?, include_archived)
    }

    #[tauri::command]
    pub fn project_colors() -> Vec<String> {
        super::project_colors_impl()
    }

    #[tauri::command]
    pub fn create_client(state: State<AppState>, name: String) -> Done {
        super::create_client_impl(&*state.db()?, &name)
    }

    #[tauri::command]
    pub fn rename_client(state: State<AppState>, id: i64, name: String) -> Done {
        super::rename_client_impl(&*state.db()?, id, &name)
    }

    #[tauri::command]
    pub fn set_client_archived(state: State<AppState>, id: i64, archived: bool) -> Done {
        super::set_client_archived_impl(&*state.db()?, id, archived)
    }

    #[tauri::command]
    pub fn delete_client(state: State<AppState>, id: i64) -> Done {
        super::delete_client_impl(&*state.db()?, id)
    }

    #[tauri::command]
    pub fn create_project(
        state: State<AppState>,
        client_id: i64,
        name: String,
        color: Option<String>,
    ) -> Done {
        super::create_project_impl(&*state.db()?, client_id, &name, color.as_deref())
    }

    #[tauri::command]
    pub fn update_project(state: State<AppState>, id: i64, change: ProjectChange) -> Done {
        super::update_project_impl(&*state.db()?, id, change)
    }

    #[tauri::command]
    pub fn set_project_archived(state: State<AppState>, id: i64, archived: bool) -> Done {
        super::set_project_archived_impl(&*state.db()?, id, archived)
    }

    #[tauri::command]
    pub fn delete_project(state: State<AppState>, id: i64) -> Done {
        super::delete_project_impl(&*state.db()?, id)
    }

    #[tauri::command]
    pub fn create_activity(state: State<AppState>, name: String) -> Done {
        super::create_activity_impl(&*state.db()?, &name)
    }

    #[tauri::command]
    pub fn rename_activity(state: State<AppState>, id: i64, name: String) -> Done {
        super::rename_activity_impl(&*state.db()?, id, &name)
    }

    #[tauri::command]
    pub fn set_activity_archived(state: State<AppState>, id: i64, archived: bool) -> Done {
        super::set_activity_archived_impl(&*state.db()?, id, archived)
    }

    #[tauri::command]
    pub fn delete_activity(state: State<AppState>, id: i64) -> Done {
        super::delete_activity_impl(&*state.db()?, id)
    }

    #[tauri::command]
    pub fn set_default_activity(state: State<AppState>, id: i64) -> Done {
        super::set_default_activity_impl(&*state.db()?, id)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeDelta, Utc};
    use stund_core::EntryMeta;

    use super::*;
    use crate::error::ErrorKind;

    fn add_entry(db: &Db, project_id: Option<i64>, activity_id: Option<i64>) {
        let start: DateTime<Utc> = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let meta = EntryMeta {
            project_id,
            activity_id,
            ..EntryMeta::default()
        };
        db.create_entry(&meta, start, start + TimeDelta::hours(1))
            .unwrap();
    }

    struct Fixture {
        db: Db,
        acme: i64,
        webshop: i64,
        support: i64,
        programming: i64,
    }

    fn fixture() -> Fixture {
        let db = Db::open_in_memory().unwrap();
        let acme = db.create_client("Acme AB").unwrap().id;
        let webshop = db.create_project(acme, "Webshop", None).unwrap().id;
        let support = db.create_project(acme, "Support", None).unwrap().id;
        let programming = db.default_activity().unwrap().unwrap().id;
        add_entry(&db, Some(webshop), Some(programming));
        add_entry(&db, Some(webshop), None);
        Fixture {
            db,
            acme,
            webshop,
            support,
            programming,
        }
    }

    #[test]
    fn the_catalog_counts_entries_per_project_and_activity() {
        let f = fixture();
        let catalog = get_catalog_impl(&f.db, false).unwrap();

        assert_eq!(catalog.clients.len(), 1);
        let projects: Vec<(&str, i64)> = catalog.clients[0]
            .projects
            .iter()
            .map(|p| (p.project.name.as_str(), p.entry_count))
            .collect();
        assert_eq!(projects, [("Support", 0), ("Webshop", 2)]);

        let activities: Vec<(&str, i64)> = catalog
            .activities
            .iter()
            .map(|a| (a.activity.name.as_str(), a.entry_count))
            .collect();
        assert_eq!(activities, [("Möte", 0), ("Programmering", 1)]);
        assert_eq!(catalog.default_activity_id, Some(f.programming));
    }

    #[test]
    fn archived_items_are_listed_only_on_request() {
        let f = fixture();
        let beta = f.db.create_client("Beta AB").unwrap().id;
        f.db.create_project(beta, "Intranät", None).unwrap();
        f.db.set_client_archived(beta, true).unwrap();
        f.db.set_project_archived(f.support, true).unwrap();
        f.db.set_activity_archived(f.programming, true).unwrap();

        let visible = get_catalog_impl(&f.db, false).unwrap();
        assert_eq!(visible.clients.len(), 1);
        assert_eq!(visible.clients[0].projects.len(), 1);
        assert_eq!(visible.activities.len(), 1);
        // The default is reported also when it is archived.
        assert_eq!(visible.default_activity_id, Some(f.programming));

        let everything = get_catalog_impl(&f.db, true).unwrap();
        assert_eq!(everything.clients.len(), 2);
        assert_eq!(everything.clients[0].projects.len(), 2);
        assert!(everything.clients[1].client.archived);
        assert_eq!(everything.clients[1].projects.len(), 1);
        assert_eq!(everything.activities.len(), 2);
    }

    #[test]
    fn a_client_whose_projects_are_all_archived_is_still_listed() {
        let f = fixture();
        f.db.set_project_archived(f.webshop, true).unwrap();
        f.db.set_project_archived(f.support, true).unwrap();

        let catalog = get_catalog_impl(&f.db, false).unwrap();
        assert_eq!(catalog.clients.len(), 1);
        assert_eq!(catalog.clients[0].client.id, f.acme);
        assert!(catalog.clients[0].projects.is_empty());
    }

    #[test]
    fn without_a_default_activity_the_id_is_missing() {
        let f = fixture();
        f.db.delete_setting("default_activity_id").unwrap();
        assert_eq!(
            get_catalog_impl(&f.db, false).unwrap().default_activity_id,
            None
        );
    }

    #[test]
    fn client_commands_report_conflicts_and_use() {
        let f = fixture();
        assert_eq!(
            create_client_impl(&f.db, "acme ab").unwrap_err().kind,
            ErrorKind::Conflict
        );
        assert_eq!(
            create_client_impl(&f.db, "  ").unwrap_err().kind,
            ErrorKind::Validation
        );
        assert_eq!(
            delete_client_impl(&f.db, f.acme).unwrap_err().kind,
            ErrorKind::InUse
        );

        create_client_impl(&f.db, "Beta AB").unwrap();
        let beta = f.db.list_clients(false).unwrap()[1].id;
        assert_eq!(
            rename_client_impl(&f.db, beta, "ACME AB").unwrap_err().kind,
            ErrorKind::Conflict
        );
        rename_client_impl(&f.db, beta, "Gamma AB").unwrap();
        set_client_archived_impl(&f.db, beta, true).unwrap();
        assert!(f.db.get_client(beta).unwrap().archived);
        delete_client_impl(&f.db, beta).unwrap();
        assert_eq!(
            delete_client_impl(&f.db, beta).unwrap_err().kind,
            ErrorKind::NotFound
        );
    }

    #[test]
    fn project_commands_report_conflicts_and_use() {
        let f = fixture();
        assert_eq!(
            create_project_impl(&f.db, f.acme, "webshop", None)
                .unwrap_err()
                .kind,
            ErrorKind::Conflict
        );
        assert_eq!(
            create_project_impl(&f.db, f.acme, "App", Some("blue"))
                .unwrap_err()
                .kind,
            ErrorKind::Validation
        );
        let in_use = delete_project_impl(&f.db, f.webshop).unwrap_err();
        assert_eq!(in_use.kind, ErrorKind::InUse);
        assert_eq!(
            in_use.message,
            "Webshop is used by 2 time entries. Archive it instead."
        );

        create_project_impl(&f.db, f.acme, "App", Some("#abcdef")).unwrap();
        let rename = ProjectChange {
            name: Some("Webshop".to_owned()),
            ..ProjectChange::default()
        };
        assert_eq!(
            update_project_impl(&f.db, f.support, rename)
                .unwrap_err()
                .kind,
            ErrorKind::Conflict
        );
        let recolour = ProjectChange {
            name: Some("Helpdesk".to_owned()),
            color: Some("#abcdef".to_owned()),
            ..ProjectChange::default()
        };
        update_project_impl(&f.db, f.support, recolour).unwrap();
        let support = f.db.get_project(f.support).unwrap();
        assert_eq!(
            (support.name.as_str(), support.color.as_str()),
            ("Helpdesk", "#ABCDEF")
        );

        set_project_archived_impl(&f.db, f.support, true).unwrap();
        delete_project_impl(&f.db, f.support).unwrap();
    }

    #[test]
    fn activity_commands_report_conflicts_and_use() {
        let f = fixture();
        assert_eq!(
            create_activity_impl(&f.db, "MÖTE").unwrap_err().kind,
            ErrorKind::Conflict
        );
        assert_eq!(
            delete_activity_impl(&f.db, f.programming).unwrap_err().kind,
            ErrorKind::InUse
        );

        create_activity_impl(&f.db, "Code review").unwrap();
        let review = f.db.list_activities(false).unwrap()[0].id;
        assert_eq!(
            rename_activity_impl(&f.db, review, "möte")
                .unwrap_err()
                .kind,
            ErrorKind::Conflict
        );
        rename_activity_impl(&f.db, review, "Granskning").unwrap();
        set_default_activity_impl(&f.db, review).unwrap();
        assert_eq!(
            get_catalog_impl(&f.db, false).unwrap().default_activity_id,
            Some(review)
        );
        set_activity_archived_impl(&f.db, review, true).unwrap();
        delete_activity_impl(&f.db, review).unwrap();
        assert_eq!(
            set_default_activity_impl(&f.db, review).unwrap_err().kind,
            ErrorKind::NotFound
        );
    }

    #[test]
    fn the_palette_comes_from_the_core() {
        assert_eq!(project_colors_impl(), PROJECT_COLORS);
    }

    fn keys(value: &serde_json::Value) -> Vec<&str> {
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn json_shape_of_the_catalog() {
        let f = fixture();
        let json = serde_json::to_value(get_catalog_impl(&f.db, true).unwrap()).unwrap();
        assert_eq!(keys(&json), ["activities", "clients", "defaultActivityId"]);
        assert_eq!(keys(&json["clients"][0]), ["client", "projects"]);
        assert_eq!(
            keys(&json["clients"][0]["client"]),
            ["archived", "id", "name"]
        );
        assert_eq!(
            keys(&json["clients"][0]["projects"][0]),
            ["entryCount", "project"]
        );
        assert_eq!(
            keys(&json["clients"][0]["projects"][0]["project"]),
            ["archived", "clientId", "color", "id", "name"]
        );
        assert_eq!(keys(&json["activities"][0]), ["activity", "entryCount"]);
        assert_eq!(json["clients"][0]["projects"][1]["entryCount"], 2);
    }
}
