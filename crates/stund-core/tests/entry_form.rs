//! The add/edit entry form.

mod common;

use chrono::{NaiveDateTime, TimeDelta};
use chrono_tz::Europe::Stockholm;
use common::*;
use stund_core::entry_form::{form_from_entry, new_form, recalc, resolve};
use stund_core::{EntryForm, EntryMeta, FormCheck, LastEdited, ProjectRef, TimeField};

fn naive(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
}

/// A new form on 2026-12-08, as created at 14:37.
fn fresh() -> EntryForm {
    new_form(None, None, naive("2026-12-08 14:37:21"))
}

/// A form with the given texts, the end having been edited last.
fn form(start: &str, end: &str, duration: &str) -> EntryForm {
    EntryForm {
        start_text: start.to_owned(),
        end_text: end.to_owned(),
        duration_text: duration.to_owned(),
        ..fresh()
    }
}

fn check(form: EntryForm, edited: TimeField) -> FormCheck {
    recalc(form, edited, &plus_one())
}

fn texts(check: &FormCheck) -> (&str, &str, &str) {
    (
        check.form.start_text.as_str(),
        check.form.end_text.as_str(),
        check.form.duration_text.as_str(),
    )
}

fn no_errors(check: &FormCheck) -> bool {
    check.start_error.is_none() && check.end_error.is_none() && check.duration_error.is_none()
}

// --- Defaults ----------------------------------------------------------------

#[test]
fn a_new_form_covers_the_last_hour() {
    let project = ProjectRef {
        id: 3,
        name: "Webshop".to_owned(),
        color: "#3B82F6".to_owned(),
        client_id: 1,
        client_name: "Acme AB".to_owned(),
    };
    let form = new_form(Some(7), Some(project.clone()), naive("2026-12-08 14:37:21"));
    assert_eq!(form.id, None);
    assert!(!form.running);
    assert_eq!(form.date, date("2026-12-08"));
    assert_eq!(form.end_text, "14:35");
    assert_eq!(form.start_text, "13:35");
    assert_eq!(form.duration_text, "1:00");
    assert_eq!(form.last_edited, LastEdited::End);
    assert_eq!(
        form.meta,
        EntryMeta {
            project_id: Some(3),
            activity_id: Some(7),
            ticket: String::new(),
            description: String::new(),
        }
    );
    assert_eq!(form.project, Some(project));
    assert_eq!((form.original_start, form.original_end), (None, None));

    // The defaults are a valid, saveable form.
    let check = check(form, TimeField::Start);
    assert!(check.can_save && no_errors(&check));
    assert!(!check.ends_next_day && !check.long_warning);
}

#[test]
fn a_new_form_on_a_five_minute_mark_ends_now() {
    let form = new_form(None, None, naive("2026-12-08 14:35:00"));
    assert_eq!(
        (form.start_text.as_str(), form.end_text.as_str()),
        ("13:35", "14:35")
    );
}

#[test]
fn a_new_form_just_after_midnight_starts_yesterday() {
    let form = new_form(None, None, naive("2026-12-08 00:22:00"));
    assert_eq!(form.date, date("2026-12-07"));
    assert_eq!(
        (form.start_text.as_str(), form.end_text.as_str()),
        ("23:20", "00:20")
    );

    let check = check(form.clone(), TimeField::Start);
    assert!(check.can_save && check.ends_next_day);
    assert_eq!(check.form.duration_text, "1:00");
    let (start, end) = resolve(&form, &plus_one()).unwrap();
    assert_eq!(start, local("2026-12-07 23:20"));
    assert_eq!(end, Some(local("2026-12-08 00:20")));
}

// --- Linking -----------------------------------------------------------------

#[test]
fn committing_the_end_recomputes_the_duration() {
    let check = check(form("09:00", "1030", "9:99"), TimeField::End);
    assert_eq!(texts(&check), ("09:00", "10:30", "1:30"));
    assert_eq!(check.form.last_edited, LastEdited::End);
    assert!(check.can_save && no_errors(&check));
}

#[test]
fn committing_the_duration_recomputes_the_end() {
    let check = check(form("09:00", "nonsense", "1,5"), TimeField::Duration);
    assert_eq!(texts(&check), ("09:00", "10:30", "1:30"));
    assert_eq!(check.form.last_edited, LastEdited::Duration);
    assert!(check.can_save && no_errors(&check));

    for (typed, duration, end) in [
        ("3h", "3:00", "12:00"),
        ("90m", "1:30", "10:30"),
        ("0:45", "0:45", "09:45"),
    ] {
        let check = self::check(form("09:00", "", typed), TimeField::Duration);
        assert_eq!(texts(&check), ("09:00", end, duration), "{typed}");
    }
}

#[test]
fn committing_the_start_keeps_what_was_edited_last() {
    // After the duration was edited last, the end moves with the start.
    let by_duration = check(form("09:00", "", "1:30"), TimeField::Duration).form;
    let moved = check(
        EntryForm {
            start_text: "10:00".to_owned(),
            ..by_duration
        },
        TimeField::Start,
    );
    assert_eq!(texts(&moved), ("10:00", "11:30", "1:30"));
    assert_eq!(moved.form.last_edited, LastEdited::Duration);

    // After the end was edited last, the end stays and the duration changes.
    let by_end = check(form("09:00", "10:30", ""), TimeField::End).form;
    let moved = check(
        EntryForm {
            start_text: "10:00".to_owned(),
            ..by_end
        },
        TimeField::Start,
    );
    assert_eq!(texts(&moved), ("10:00", "10:30", "0:30"));
    assert_eq!(moved.form.last_edited, LastEdited::End);
}

#[test]
fn texts_are_rewritten_in_canonical_form() {
    let check = check(form("930", "17", ""), TimeField::End);
    assert_eq!(texts(&check), ("09:30", "17:00", "7:30"));
}

#[test]
fn an_end_before_the_start_is_on_the_next_day() {
    let check = check(form("23:00", "01:00", ""), TimeField::End);
    assert_eq!(texts(&check), ("23:00", "01:00", "2:00"));
    assert!(check.ends_next_day);
    assert!(check.can_save);

    let (start, end) = resolve(&check.form, &plus_one()).unwrap();
    assert_eq!(start, local("2026-12-08 23:00"));
    assert_eq!(end, Some(local("2026-12-09 01:00")));

    // The same through the duration.
    let check = self::check(form("23:00", "", "2h"), TimeField::Duration);
    assert_eq!(check.form.end_text, "01:00");
    assert!(check.ends_next_day);
}

#[test]
fn an_end_on_the_same_day_does_not_end_the_next_day() {
    let check = check(form("09:00", "10:30", ""), TimeField::End);
    assert!(!check.ends_next_day);
}

#[test]
fn start_equal_to_end_is_an_error_on_the_end() {
    let check = check(form("09:00", "9", "1:00"), TimeField::End);
    assert_eq!(
        check.end_error.as_deref(),
        Some("Start and end are the same.")
    );
    assert_eq!(
        (check.start_error.as_ref(), check.duration_error.as_ref()),
        (None, None)
    );
    assert!(!check.can_save);
    // The end is still shown canonically; the duration is left alone.
    assert_eq!(texts(&check), ("09:00", "09:00", "1:00"));
    assert!(resolve(&check.form, &plus_one()).is_err());
}

#[test]
fn an_unreadable_start_keeps_its_text_and_leaves_the_rest_alone() {
    let check = check(form("25:00", "10:30", "1:30"), TimeField::Start);
    assert_eq!(
        check.start_error.as_deref(),
        Some("Could not read \"25:00\" as a time. Try 9, 930 or 09:30.")
    );
    assert_eq!(texts(&check), ("25:00", "10:30", "1:30"));
    assert_eq!(
        (check.end_error.as_ref(), check.duration_error.as_ref()),
        (None, None)
    );
    assert!(!check.can_save);
}

#[test]
fn an_unreadable_end_or_duration_gets_the_message() {
    let check_end = check(form("09:00", "soon", "1:30"), TimeField::End);
    assert_eq!(
        check_end.end_error.as_deref(),
        Some("Could not read \"soon\" as a time. Try 9, 930 or 09:30.")
    );
    assert_eq!(texts(&check_end), ("09:00", "soon", "1:30"));
    assert!(!check_end.can_save);

    let check_duration = check(form("09:00", "10:30", "abc"), TimeField::Duration);
    assert_eq!(
        check_duration.duration_error.as_deref(),
        Some("Could not read \"abc\" as a duration. Try 1:30, 1.5 or 1h 30m.")
    );
    assert_eq!(texts(&check_duration), ("09:00", "10:30", "abc"));
    assert!(!check_duration.can_save);

    let zero = check(form("09:00", "10:30", "0"), TimeField::Duration);
    assert_eq!(
        zero.duration_error.as_deref(),
        Some("Duration must be greater than zero.")
    );
    let seconds_only = check(form("09:00", "10:30", "45s"), TimeField::Duration);
    assert_eq!(
        seconds_only.duration_error.as_deref(),
        Some("Duration must be at least one minute.")
    );
}

#[test]
fn fixing_a_field_clears_its_error() {
    let broken = check(form("09:00", "soon", "1:30"), TimeField::End);
    assert!(!broken.can_save);
    // Typing a duration instead replaces the unreadable end.
    let fixed = check(broken.form, TimeField::Duration);
    assert_eq!(texts(&fixed), ("09:00", "10:30", "1:30"));
    assert!(fixed.can_save);
}

#[test]
fn a_long_duration_warns_but_can_be_saved() {
    let check = check(form("06:00", "", "17h"), TimeField::Duration);
    assert!(check.long_warning);
    assert!(check.can_save);
    assert_eq!(texts(&check), ("06:00", "23:00", "17:00"));

    let sixteen = self::check(form("06:00", "", "16h"), TimeField::Duration);
    assert!(!sixteen.long_warning);
}

#[test]
fn changing_the_date_counts_as_committing_the_start() {
    let by_end = check(form("23:00", "01:00", ""), TimeField::End).form;
    let moved = check(
        EntryForm {
            date: date("2026-11-30"),
            ..by_end
        },
        TimeField::Start,
    );
    assert_eq!(texts(&moved), ("23:00", "01:00", "2:00"));
    let (start, end) = resolve(&moved.form, &plus_one()).unwrap();
    assert_eq!(start, local("2026-11-30 23:00"));
    assert_eq!(end, Some(local("2026-12-01 01:00")));
}

// --- Editing -------------------------------------------------------------------

#[test]
fn a_form_from_a_finished_entry_shows_its_times() {
    let db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let entry = db
        .create_entry(
            &meta(Some(webshop.id), None, "PROJ-123", "Did some work"),
            local("2026-12-08 09:00"),
            local("2026-12-08 10:20"),
        )
        .unwrap();
    let form = form_from_entry(&db.get_entry(entry.id).unwrap(), &plus_one());

    assert_eq!(form.id, Some(entry.id));
    assert!(!form.running);
    assert_eq!(form.meta, entry.meta());
    assert_eq!(form.project.as_ref().unwrap().client_name, "Acme AB");
    assert_eq!(form.activity, None);
    assert_eq!(form.date, date("2026-12-08"));
    assert_eq!(
        (
            form.start_text.as_str(),
            form.end_text.as_str(),
            form.duration_text.as_str()
        ),
        ("09:00", "10:20", "1:20")
    );
    assert_eq!(form.last_edited, LastEdited::End);
    assert_eq!(form.original_start, Some(entry.start));
    assert_eq!(form.original_end, entry.end);
}

#[test]
fn a_form_from_a_running_entry_has_no_end() {
    let mut db = db();
    let running = db
        .start_timer(&described("going"), local("2026-12-08 11:00"))
        .unwrap();
    let form = form_from_entry(&db.get_entry(running.id).unwrap(), &plus_one());
    assert!(form.running);
    assert_eq!(
        (
            form.start_text.as_str(),
            form.end_text.as_str(),
            form.duration_text.as_str()
        ),
        ("11:00", "", "")
    );
    assert_eq!(resolve(&form, &plus_one()).unwrap(), (running.start, None));

    // Only the start is checked, and end and duration stay empty.
    let moved = check(
        EntryForm {
            start_text: "1030".to_owned(),
            end_text: "junk".to_owned(),
            ..form.clone()
        },
        TimeField::Start,
    );
    assert_eq!(texts(&moved), ("10:30", "", ""));
    assert!(moved.can_save && !moved.ends_next_day && !moved.long_warning);
    assert_eq!(
        resolve(&moved.form, &plus_one()).unwrap(),
        (local("2026-12-08 10:30"), None)
    );

    let broken = check(
        EntryForm {
            start_text: "25".to_owned(),
            ..form
        },
        TimeField::Start,
    );
    assert!(broken.start_error.is_some() && !broken.can_save);
}

#[test]
fn unchanged_times_keep_their_seconds() {
    let mut db = db();
    let start = local("2026-12-08 09:00") + TimeDelta::seconds(37);
    let end = local("2026-12-08 10:20") + TimeDelta::seconds(12);
    let id = db.start_timer(&described("timed"), start).unwrap().id;
    db.stop_timer(end).unwrap();

    let form = form_from_entry(&db.get_entry(id).unwrap(), &plus_one());
    assert_eq!(
        (
            form.start_text.as_str(),
            form.end_text.as_str(),
            form.duration_text.as_str()
        ),
        ("09:00", "10:20", "1:20")
    );
    assert_eq!(resolve(&form, &plus_one()).unwrap(), (start, Some(end)));

    // A recalc without a change does not lose them either.
    let rechecked = check(form.clone(), TimeField::Start).form;
    assert_eq!(
        resolve(&rechecked, &plus_one()).unwrap(),
        (start, Some(end))
    );

    // Changing only the end: the start keeps its seconds, the end is on the minute.
    let changed = check(
        EntryForm {
            end_text: "10:30".to_owned(),
            ..form.clone()
        },
        TimeField::End,
    )
    .form;
    assert_eq!(
        resolve(&changed, &plus_one()).unwrap(),
        (start, Some(local("2026-12-08 10:30")))
    );

    // Changing only the start: the end keeps its seconds.
    let changed = check(
        EntryForm {
            start_text: "08:45".to_owned(),
            ..form
        },
        TimeField::Start,
    )
    .form;
    assert_eq!(
        resolve(&changed, &plus_one()).unwrap(),
        (local("2026-12-08 08:45"), Some(end))
    );
}

#[test]
fn saving_an_untouched_form_changes_nothing() {
    let mut db = db();
    let start = local("2026-12-08 09:00") + TimeDelta::seconds(37);
    let end = local("2026-12-08 10:20") + TimeDelta::seconds(12);
    let id = db.start_timer(&described("timed"), start).unwrap().id;
    let before = db.stop_timer(end).unwrap().unwrap();

    let form = form_from_entry(&db.get_entry(id).unwrap(), &plus_one());
    let saved = db.save_form(&form, &plus_one(), end).unwrap();
    assert_eq!(saved, before);
}

#[test]
fn an_entry_shorter_than_a_minute_can_be_opened_and_saved() {
    let mut db = db();
    let start = local("2026-12-08 09:00") + TimeDelta::seconds(5);
    let end = local("2026-12-08 09:00") + TimeDelta::seconds(12);
    let id = db.start_timer(&described("short"), start).unwrap().id;
    let before = db.stop_timer(end).unwrap().unwrap();

    // Start and end show the same minute, and that is not an error here.
    let form = form_from_entry(&db.get_entry(id).unwrap(), &plus_one());
    let checked = check(form.clone(), TimeField::Start);
    assert_eq!(texts(&checked), ("09:00", "09:00", "0:00"));
    assert!(no_errors(&checked) && checked.can_save);
    assert_eq!(
        resolve(&checked.form, &plus_one()).unwrap(),
        (start, Some(end))
    );

    // Saving it with another description leaves its times alone.
    let mut edited = checked.form;
    edited.meta.description = "renamed".to_owned();
    let saved = db.save_form(&edited, &plus_one(), end).unwrap();
    assert_eq!((saved.start, saved.end), (before.start, before.end));
    assert_eq!(saved.description, "renamed");

    // Typing the same time into both fields of any other form is still refused.
    let moved = check(
        EntryForm {
            start_text: "10:00".to_owned(),
            end_text: "10:00".to_owned(),
            ..form
        },
        TimeField::End,
    );
    assert_eq!(
        moved.end_error.as_deref(),
        Some("Start and end are the same.")
    );
    assert!(resolve(&moved.form, &plus_one()).is_err());
}

// --- Daylight saving time --------------------------------------------------------

#[test]
fn a_start_in_the_spring_gap_is_an_error() {
    let form = EntryForm {
        date: date("2027-03-28"),
        ..form("02:30", "04:00", "")
    };
    let check = recalc(form, TimeField::Start, &Stockholm);
    assert_eq!(
        check.start_error.as_deref(),
        Some("02:30 does not exist on 2027-03-28 (daylight saving time).")
    );
    assert!(!check.can_save);
    assert_eq!(check.form.start_text, "02:30");
}

#[test]
fn a_duration_across_the_spring_gap_is_real_time() {
    let form = EntryForm {
        date: date("2027-03-28"),
        ..form("01:00", "04:00", "")
    };
    let check = recalc(form, TimeField::End, &Stockholm);
    assert_eq!(check.form.duration_text, "2:00");
    assert!(check.can_save);
}

#[test]
fn an_entry_in_the_repeated_autumn_hour_keeps_its_instant() {
    // 02:30 happens twice on 2027-10-31; this entry started in the second one.
    let mut db = db();
    let start = utc("2027-10-31 01:30:00");
    let end = utc("2027-10-31 02:15:00");
    let id = db.start_timer(&described("late"), start).unwrap().id;
    db.stop_timer(end).unwrap();

    let form = form_from_entry(&db.get_entry(id).unwrap(), &Stockholm);
    assert_eq!(
        (form.start_text.as_str(), form.end_text.as_str()),
        ("02:30", "03:15")
    );
    assert_eq!(resolve(&form, &Stockholm).unwrap(), (start, Some(end)));
}

// --- Saving ----------------------------------------------------------------------

#[test]
fn save_form_creates_updates_and_reports_unknown_ids() {
    let mut db = db();
    let tz = plus_one();
    let now = local("2026-12-08 18:00");
    let webshop = project(&db, "Acme AB", "Webshop");

    // Create.
    let mut new = form("13:00", "15:30", "");
    new.meta = meta(Some(webshop.id), None, "", "PROJ-9 | Planning");
    let created = db.save_form(&new, &tz, now).unwrap();
    assert_eq!(created.start, local("2026-12-08 13:00"));
    assert_eq!(created.end, Some(local("2026-12-08 15:30")));
    assert_eq!(
        (created.ticket.as_str(), created.description.as_str()),
        ("PROJ-9", "Planning")
    );

    // Update: a three-hour duration typed into the form.
    let mut edit = form_from_entry(&db.get_entry(created.id).unwrap(), &tz);
    edit.duration_text = "3h".to_owned();
    let edit = recalc(edit, TimeField::Duration, &tz).form;
    assert_eq!(edit.end_text, "16:00");
    let updated = db.save_form(&edit, &tz, now).unwrap();
    assert_eq!(updated.id, created.id);
    assert_eq!(updated.end, Some(local("2026-12-08 16:00")));

    // Unknown id.
    let gone = EntryForm {
        id: Some(999),
        ..edit
    };
    assert_not_found(db.save_form(&gone, &tz, now), "entry", 999);

    // A form that cannot be read is refused with the message to show.
    assert_eq!(
        validation_message(db.save_form(&form("25:00", "10:00", ""), &tz, now)),
        "Could not read \"25:00\" as a time. Try 9, 930 or 09:30."
    );
}

#[test]
fn save_form_moves_the_start_of_the_running_entry() {
    let mut db = db();
    let tz = plus_one();
    let running = db
        .start_timer(&described("going"), local("2026-12-08 11:00"))
        .unwrap();
    let now = local("2026-12-08 12:00");

    let mut edit = form_from_entry(&db.get_entry(running.id).unwrap(), &tz);
    edit.start_text = "10:30".to_owned();
    let saved = db.save_form(&edit, &tz, now).unwrap();
    assert!(saved.is_running());
    assert_eq!(saved.start, local("2026-12-08 10:30"));

    // Not into the future.
    edit.start_text = "12:30".to_owned();
    assert_eq!(
        validation_message(db.save_form(&edit, &tz, now)),
        "A running timer cannot start in the future."
    );
}

// --- Serialisation -----------------------------------------------------------------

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
fn json_shape_of_form_and_check() {
    let db = db();
    let entry = db
        .create_entry(
            &described("x"),
            local("2026-12-08 09:00"),
            local("2026-12-08 10:20"),
        )
        .unwrap();
    let form = form_from_entry(&db.get_entry(entry.id).unwrap(), &plus_one());
    let check = check(form.clone(), TimeField::Duration);

    let json = serde_json::to_value(&check).unwrap();
    assert_eq!(
        keys(&json),
        [
            "canSave",
            "durationError",
            "endError",
            "endsNextDay",
            "form",
            "longWarning",
            "startError",
        ]
    );
    assert_eq!(
        keys(&json["form"]),
        [
            "activity",
            "date",
            "durationText",
            "endText",
            "id",
            "lastEdited",
            "meta",
            "originalEnd",
            "originalStart",
            "project",
            "running",
            "startText",
        ]
    );
    assert_eq!(json["form"]["lastEdited"], "duration");
    assert_eq!(json["form"]["date"], "2026-12-08");
    assert_eq!(json["form"]["originalStart"], entry.start.timestamp());
    assert!(json["startError"].is_null());
    assert_eq!(serde_json::from_value::<FormCheck>(json).unwrap(), check);

    let new = serde_json::to_value(fresh()).unwrap();
    assert_eq!(new["lastEdited"], "end");
    assert!(new["id"].is_null() && new["originalStart"].is_null() && new["project"].is_null());
    assert_eq!(serde_json::from_value::<EntryForm>(new).unwrap(), fresh());

    for (field, text) in [
        (TimeField::Start, "start"),
        (TimeField::End, "end"),
        (TimeField::Duration, "duration"),
    ] {
        assert_eq!(serde_json::to_value(field).unwrap(), text);
        assert_eq!(
            serde_json::from_value::<TimeField>(text.into()).unwrap(),
            field
        );
    }
}
