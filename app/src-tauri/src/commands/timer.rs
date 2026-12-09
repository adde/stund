//! Timer commands.

use chrono::{DateTime, Utc};
use stund_core::{Db, EntryMeta};

use crate::error::CommandError;

pub fn start_timer_impl(
    db: &mut Db,
    meta: &EntryMeta,
    now: DateTime<Utc>,
) -> Result<(), CommandError> {
    db.start_timer(meta, now)?;
    Ok(())
}

pub fn stop_timer_impl(db: &mut Db, now: DateTime<Utc>) -> Result<(), CommandError> {
    db.stop_timer(now)?;
    Ok(())
}

pub fn discard_timer_impl(db: &mut Db) -> Result<(), CommandError> {
    db.discard_timer()?;
    Ok(())
}

/// Changes the classification of the running entry.
pub fn update_running_meta_impl(db: &Db, meta: &EntryMeta) -> Result<(), CommandError> {
    let running = db
        .running_entry()?
        .ok_or_else(|| CommandError::not_found("No timer is running."))?;
    db.update_entry_meta(running.entry.id, meta)?;
    Ok(())
}

pub fn continue_entry_impl(db: &mut Db, id: i64, now: DateTime<Utc>) -> Result<(), CommandError> {
    db.continue_entry(id, now)?;
    Ok(())
}

#[cfg(feature = "gui")]
pub mod cmd {
    use chrono::Utc;
    use stund_core::EntryMeta;
    use tauri::State;

    use crate::error::CommandError;
    use crate::state::AppState;

    #[tauri::command]
    pub fn start_timer(state: State<AppState>, meta: EntryMeta) -> Result<(), CommandError> {
        let mut db = state.db()?;
        super::start_timer_impl(&mut db, &meta, Utc::now())
    }

    #[tauri::command]
    pub fn stop_timer(state: State<AppState>) -> Result<(), CommandError> {
        let mut db = state.db()?;
        super::stop_timer_impl(&mut db, Utc::now())
    }

    #[tauri::command]
    pub fn discard_timer(state: State<AppState>) -> Result<(), CommandError> {
        let mut db = state.db()?;
        super::discard_timer_impl(&mut db)
    }

    #[tauri::command]
    pub fn update_running_meta(
        state: State<AppState>,
        meta: EntryMeta,
    ) -> Result<(), CommandError> {
        let db = state.db()?;
        super::update_running_meta_impl(&db, &meta)
    }

    #[tauri::command]
    pub fn continue_entry(state: State<AppState>, id: i64) -> Result<(), CommandError> {
        let mut db = state.db()?;
        super::continue_entry_impl(&mut db, id, Utc::now())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, TimeDelta};

    use super::*;
    use crate::commands::snapshot::get_snapshot_impl;
    use crate::error::ErrorKind;

    fn at(minutes: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap() + TimeDelta::minutes(minutes)
    }

    fn described(description: &str) -> EntryMeta {
        EntryMeta {
            description: description.to_owned(),
            ..EntryMeta::default()
        }
    }

    fn all_entries(db: &Db) -> Vec<stund_core::EntryDetails> {
        db.list_entries(DateTime::<Utc>::MIN_UTC, DateTime::<Utc>::MAX_UTC)
            .unwrap()
    }

    #[test]
    fn starting_while_one_runs_stops_the_first() {
        let mut db = Db::open_in_memory().unwrap();
        start_timer_impl(&mut db, &described("first"), at(0)).unwrap();
        start_timer_impl(&mut db, &described("second"), at(20)).unwrap();

        let entries = all_entries(&db);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].entry.description, "second");
        assert!(entries[0].entry.is_running());
        assert_eq!(entries[1].entry.description, "first");
        assert_eq!(entries[1].entry.end, Some(at(20)));
    }

    #[test]
    fn stopping_ends_the_running_entry() {
        let mut db = Db::open_in_memory().unwrap();
        start_timer_impl(&mut db, &EntryMeta::default(), at(0)).unwrap();

        stop_timer_impl(&mut db, at(5)).unwrap();
        assert_eq!(db.running_entry().unwrap(), None);
        assert_eq!(all_entries(&db)[0].entry.end, Some(at(5)));

        // Nothing running is not an error.
        stop_timer_impl(&mut db, at(6)).unwrap();
    }

    #[test]
    fn discarding_removes_the_running_entry() {
        let mut db = Db::open_in_memory().unwrap();
        start_timer_impl(&mut db, &EntryMeta::default(), at(0)).unwrap();
        discard_timer_impl(&mut db).unwrap();
        assert!(all_entries(&db).is_empty());
        discard_timer_impl(&mut db).unwrap();
    }

    #[test]
    fn updating_the_running_meta_needs_a_running_timer() {
        let db = Db::open_in_memory().unwrap();
        let error = update_running_meta_impl(&db, &described("x")).unwrap_err();
        assert_eq!(error.kind, ErrorKind::NotFound);
        assert_eq!(error.message, "No timer is running.");
    }

    #[test]
    fn the_pipe_shorthand_shows_up_in_the_snapshot() {
        let mut db = Db::open_in_memory().unwrap();
        start_timer_impl(&mut db, &EntryMeta::default(), at(0)).unwrap();
        update_running_meta_impl(&db, &described("PROJ-1 | Fix login")).unwrap();

        let tz = FixedOffset::east_opt(3600).unwrap();
        let snapshot = get_snapshot_impl(&db, None, at(10), &tz).unwrap();
        let running = snapshot.running.unwrap();
        assert_eq!(running.ticket, "PROJ-1");
        assert_eq!(running.description, "Fix login");
        assert_eq!(running.end, None);
    }

    #[test]
    fn an_unknown_project_is_reported_as_not_found() {
        let mut db = Db::open_in_memory().unwrap();
        let meta = EntryMeta {
            project_id: Some(999),
            ..EntryMeta::default()
        };
        let error = start_timer_impl(&mut db, &meta, at(0)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::NotFound);
        assert_eq!(error.message, "That project no longer exists.");
    }

    #[test]
    fn continuing_copies_the_classification() {
        let mut db = Db::open_in_memory().unwrap();
        let client = db.create_client("Acme AB").unwrap();
        let project = db.create_project(client.id, "Webshop", None).unwrap();
        let meta = EntryMeta {
            project_id: Some(project.id),
            activity_id: db.default_activity().unwrap().map(|a| a.id),
            ticket: "PROJ-123".to_owned(),
            description: "Did some work".to_owned(),
        };
        let source = db.create_entry(&meta, at(0), at(30)).unwrap();

        continue_entry_impl(&mut db, source.id, at(60)).unwrap();
        let running = db.running_entry().unwrap().unwrap().entry;
        assert_ne!(running.id, source.id);
        assert_eq!(running.meta(), meta);
        assert_eq!(running.start, at(60));

        let error = continue_entry_impl(&mut db, 999, at(70)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::NotFound);
    }

    #[test]
    fn entry_meta_arrives_in_camel_case() {
        let meta: EntryMeta = serde_json::from_value(serde_json::json!({
            "projectId": 3,
            "activityId": null,
            "ticket": "PROJ-1",
            "description": "Fix login",
        }))
        .unwrap();
        assert_eq!(meta.project_id, Some(3));
        assert_eq!(meta.activity_id, None);
    }
}
