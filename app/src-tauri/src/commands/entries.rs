//! Commands behind the add/edit entry dialog, and deleting entries. The
//! form's behaviour is in `stund_core::entry_form`.

use chrono::{DateTime, TimeZone, Utc};
use stund_core::entry_form::{form_from_entry, new_form, recalc};
use stund_core::{Db, EntryForm, FormCheck, TimeField};

use crate::error::CommandError;

/// A form for a new entry: the last hour, the default activity, and the
/// project of the most recent entry when it can still be picked.
pub fn entry_form_new_impl<Tz: TimeZone>(
    db: &Db,
    now: DateTime<Utc>,
    tz: &Tz,
) -> Result<EntryForm, CommandError> {
    let default_activity = db
        .default_activity()?
        .filter(|activity| !activity.archived)
        .map(|activity| activity.id);

    let pickable = db.project_tree(false)?;
    let last_project = db
        .latest_entry()?
        .and_then(|details| details.project)
        .filter(|project| {
            pickable
                .iter()
                .flat_map(|client| &client.projects)
                .any(|candidate| candidate.id == project.id)
        });

    let now_local = now.with_timezone(tz).naive_local();
    Ok(new_form(default_activity, last_project, now_local))
}

pub fn entry_form_edit_impl<Tz: TimeZone>(
    db: &Db,
    id: i64,
    tz: &Tz,
) -> Result<EntryForm, CommandError> {
    Ok(form_from_entry(&db.get_entry(id)?, tz))
}

pub fn entry_form_recalc_impl<Tz: TimeZone>(
    form: EntryForm,
    edited: TimeField,
    tz: &Tz,
) -> FormCheck {
    recalc(form, edited, tz)
}

pub fn entry_form_save_impl<Tz: TimeZone>(
    db: &mut Db,
    form: &EntryForm,
    now: DateTime<Utc>,
    tz: &Tz,
) -> Result<(), CommandError> {
    db.save_form(form, tz, now)?;
    Ok(())
}

pub fn delete_entry_impl(db: &Db, id: i64) -> Result<(), CommandError> {
    db.delete_entry(id)?;
    Ok(())
}

#[cfg(feature = "gui")]
pub mod cmd {
    use chrono::{Local, Utc};
    use stund_core::{EntryForm, FormCheck, TimeField};
    use tauri::State;

    use crate::error::CommandError;
    use crate::state::AppState;

    #[tauri::command]
    pub fn entry_form_new(state: State<AppState>) -> Result<EntryForm, CommandError> {
        let db = state.db()?;
        super::entry_form_new_impl(&db, Utc::now(), &Local)
    }

    #[tauri::command]
    pub fn entry_form_edit(state: State<AppState>, id: i64) -> Result<EntryForm, CommandError> {
        let db = state.db()?;
        super::entry_form_edit_impl(&db, id, &Local)
    }

    #[tauri::command]
    pub fn entry_form_recalc(form: EntryForm, edited: TimeField) -> FormCheck {
        super::entry_form_recalc_impl(form, edited, &Local)
    }

    #[tauri::command]
    pub fn entry_form_save(state: State<AppState>, form: EntryForm) -> Result<(), CommandError> {
        let mut db = state.db()?;
        super::entry_form_save_impl(&mut db, &form, Utc::now(), &Local)
    }

    #[tauri::command]
    pub fn delete_entry(state: State<AppState>, id: i64) -> Result<(), CommandError> {
        let db = state.db()?;
        super::delete_entry_impl(&db, id)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, NaiveDateTime};
    use stund_core::EntryMeta;

    use super::*;
    use crate::error::ErrorKind;

    fn tz() -> FixedOffset {
        FixedOffset::east_opt(3600).unwrap()
    }

    fn local(text: &str) -> DateTime<Utc> {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M")
            .unwrap()
            .and_local_timezone(tz())
            .unwrap()
            .with_timezone(&Utc)
    }

    fn with_project(project_id: i64) -> EntryMeta {
        EntryMeta {
            project_id: Some(project_id),
            ..EntryMeta::default()
        }
    }

    #[test]
    fn a_new_form_has_the_defaults() {
        let db = Db::open_in_memory().unwrap();
        let form = entry_form_new_impl(&db, local("2026-12-08 14:37"), &tz()).unwrap();
        assert_eq!(form.id, None);
        assert_eq!(form.date.to_string(), "2026-12-08");
        assert_eq!(
            (
                form.start_text.as_str(),
                form.end_text.as_str(),
                form.duration_text.as_str()
            ),
            ("13:35", "14:35", "1:00")
        );
        assert_eq!(
            form.meta.activity_id,
            db.default_activity().unwrap().map(|a| a.id)
        );
        assert_eq!(form.meta.project_id, None);
    }

    #[test]
    fn a_new_form_takes_the_project_of_the_latest_entry() {
        let db = Db::open_in_memory().unwrap();
        let client = db.create_client("Acme AB").unwrap();
        let webshop = db.create_project(client.id, "Webshop", None).unwrap();
        let support = db.create_project(client.id, "Support", None).unwrap();
        db.create_entry(
            &with_project(support.id),
            local("2026-12-07 09:00"),
            local("2026-12-07 10:00"),
        )
        .unwrap();
        db.create_entry(
            &with_project(webshop.id),
            local("2026-12-08 09:00"),
            local("2026-12-08 10:00"),
        )
        .unwrap();
        let now = local("2026-12-08 14:37");

        let form = entry_form_new_impl(&db, now, &tz()).unwrap();
        assert_eq!(form.meta.project_id, Some(webshop.id));
        assert_eq!(form.project.as_ref().unwrap().name, "Webshop");

        // An archived project is not suggested, and neither is a project of
        // an archived client.
        db.set_project_archived(webshop.id, true).unwrap();
        let form = entry_form_new_impl(&db, now, &tz()).unwrap();
        assert_eq!((form.meta.project_id, form.project), (None, None));

        db.set_project_archived(webshop.id, false).unwrap();
        db.set_client_archived(client.id, true).unwrap();
        let form = entry_form_new_impl(&db, now, &tz()).unwrap();
        assert_eq!(form.meta.project_id, None);
    }

    #[test]
    fn a_new_form_does_not_preselect_an_archived_default_activity() {
        let db = Db::open_in_memory().unwrap();
        let default = db.default_activity().unwrap().unwrap();
        db.set_activity_archived(default.id, true).unwrap();
        let form = entry_form_new_impl(&db, local("2026-12-08 14:37"), &tz()).unwrap();
        assert_eq!(form.meta.activity_id, None);
    }

    #[test]
    fn editing_recalculating_and_saving_an_entry() {
        let mut db = Db::open_in_memory().unwrap();
        let entry = db
            .create_entry(
                &EntryMeta::default(),
                local("2026-12-07 13:00"),
                local("2026-12-07 15:30"),
            )
            .unwrap();
        let now = local("2026-12-08 14:37");

        let mut form = entry_form_edit_impl(&db, entry.id, &tz()).unwrap();
        assert_eq!(form.id, Some(entry.id));
        assert_eq!(form.duration_text, "2:30");

        form.duration_text = "3h".to_owned();
        let check = entry_form_recalc_impl(form, TimeField::Duration, &tz());
        assert_eq!(check.form.end_text, "16:00");
        assert!(check.can_save);

        entry_form_save_impl(&mut db, &check.form, now, &tz()).unwrap();
        assert_eq!(
            db.get_entry(entry.id).unwrap().entry.end,
            Some(local("2026-12-07 16:00"))
        );

        // A new entry through the form.
        let mut new = entry_form_new_impl(&db, now, &tz()).unwrap();
        new.meta.description = "Added by hand".to_owned();
        entry_form_save_impl(&mut db, &new, now, &tz()).unwrap();
        let latest = db.latest_entry().unwrap().unwrap().entry;
        assert_eq!(latest.description, "Added by hand");
        assert_eq!(latest.start, local("2026-12-08 13:35"));
    }

    #[test]
    fn errors_carry_their_kind() {
        let mut db = Db::open_in_memory().unwrap();
        let now = local("2026-12-08 14:37");

        let gone = entry_form_edit_impl(&db, 999, &tz()).unwrap_err();
        assert_eq!(gone.kind, ErrorKind::NotFound);

        let mut form = entry_form_new_impl(&db, now, &tz()).unwrap();
        form.start_text = "25:00".to_owned();
        let unreadable = entry_form_save_impl(&mut db, &form, now, &tz()).unwrap_err();
        assert_eq!(unreadable.kind, ErrorKind::Validation);
        assert!(unreadable.message.starts_with("Could not read"));

        form.start_text = "09:00".to_owned();
        form.id = Some(999);
        let missing = entry_form_save_impl(&mut db, &form, now, &tz()).unwrap_err();
        assert_eq!(missing.kind, ErrorKind::NotFound);
    }

    #[test]
    fn deleting_an_entry() {
        let mut db = Db::open_in_memory().unwrap();
        let entry = db
            .create_entry(
                &EntryMeta::default(),
                local("2026-12-07 13:00"),
                local("2026-12-07 15:30"),
            )
            .unwrap();
        delete_entry_impl(&db, entry.id).unwrap();
        assert_eq!(
            delete_entry_impl(&db, entry.id).unwrap_err().kind,
            ErrorKind::NotFound
        );

        // Deleting the running entry is the same as discarding the timer.
        let running = db
            .start_timer(&EntryMeta::default(), local("2026-12-08 09:00"))
            .unwrap();
        delete_entry_impl(&db, running.id).unwrap();
        assert_eq!(db.running_entry().unwrap(), None);
    }
}
