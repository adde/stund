//! Time entries: classification rules, manual entries, editing, listing and
//! grouping by day.

mod common;

use common::*;
use stund_core::{EntryDetails, EntryMeta, group_by_day, total_seconds};

// --- Meta ------------------------------------------------------------------

#[test]
fn description_whitespace_is_cleaned_up() {
    let db = db();
    let cleaned = db
        .normalize_meta(&described("  line one\nline two\r\n\tindented  "))
        .unwrap();
    assert_eq!(cleaned.description, "line one line two   indented");
    assert_eq!(cleaned.ticket, "");
}

#[test]
fn ticket_whitespace_is_collapsed() {
    let db = db();
    let cleaned = db
        .normalize_meta(&meta(None, None, "  PROJ \t 123 ", "x"))
        .unwrap();
    assert_eq!(cleaned.ticket, "PROJ 123");
}

#[test]
fn pipe_shorthand_splits_ticket_from_description() {
    let db = db();
    let split = |ticket: &str, description: &str| -> (String, String) {
        let cleaned = db
            .normalize_meta(&meta(None, None, ticket, description))
            .unwrap();
        (cleaned.ticket, cleaned.description)
    };
    let pair = |ticket: &str, description: &str| (ticket.to_owned(), description.to_owned());

    assert_eq!(
        split("", "PROJ-123 | Did some work"),
        pair("PROJ-123", "Did some work")
    );
    // Only the first pipe splits.
    assert_eq!(split("", "A | B | C"), pair("A", "B | C"));
    // An explicit ticket prevents splitting.
    assert_eq!(split("X-1", "A | B"), pair("X-1", "A | B"));
    // No spaces around the pipe: not the shorthand.
    assert_eq!(split("", "a|b"), pair("", "a|b"));
    // An empty right part is fine.
    assert_eq!(split("", "PROJ-123 | "), pair("", "PROJ-123 |"));
    assert_eq!(split("", "PROJ-123 |  x"), pair("PROJ-123", "x"));

    // A left part longer than a ticket may be prevents splitting.
    let long_left = format!("{} | rest", "x".repeat(51));
    assert_eq!(split("", &long_left), pair("", &long_left));
    let longest_left = format!("{} | rest", "x".repeat(50));
    assert_eq!(split("", &longest_left), pair(&"x".repeat(50), "rest"));
}

#[test]
fn normalising_twice_changes_nothing_more() {
    let db = db();
    let once = db
        .normalize_meta(&described(" PROJ-123 | Did\tsome work "))
        .unwrap();
    assert_eq!(db.normalize_meta(&once).unwrap(), once);
}

#[test]
fn too_long_description_and_ticket_are_rejected() {
    let db = db();
    assert_eq!(
        validation_message(db.normalize_meta(&described(&"x".repeat(501)))),
        "Description cannot be longer than 500 characters."
    );
    assert!(db.normalize_meta(&described(&"ö".repeat(500))).is_ok());

    assert_eq!(
        validation_message(db.normalize_meta(&meta(None, None, &"x".repeat(51), ""))),
        "Ticket number cannot be longer than 50 characters."
    );
    assert!(
        db.normalize_meta(&meta(None, None, &"ö".repeat(50), ""))
            .is_ok()
    );
}

#[test]
fn project_and_activity_must_exist_but_may_be_archived() {
    let db = db();
    assert_not_found(
        db.normalize_meta(&meta(Some(999), None, "", "")),
        "project",
        999,
    );
    assert_not_found(
        db.normalize_meta(&meta(None, Some(999), "", "")),
        "activity",
        999,
    );

    let webshop = project(&db, "Acme AB", "Webshop");
    let meeting = activity(&db, "Möte");
    db.set_project_archived(webshop.id, true).unwrap();
    db.set_activity_archived(meeting.id, true).unwrap();
    let archived = meta(Some(webshop.id), Some(meeting.id), "", "");
    assert_eq!(db.normalize_meta(&archived).unwrap(), archived);
    let entry = db
        .create_entry(
            &archived,
            utc("2026-12-08 09:00:00"),
            utc("2026-12-08 10:00:00"),
        )
        .unwrap();
    assert_eq!(entry.project_id, Some(webshop.id));
}

// --- Entries ---------------------------------------------------------------

#[test]
fn a_manual_entry_is_stored_normalised() {
    let db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let entry = db
        .create_entry(
            &meta(Some(webshop.id), None, "", "PROJ-123 | Did some work"),
            utc("2026-12-08 09:00:00") + chrono::TimeDelta::milliseconds(900),
            utc("2026-12-08 10:30:00"),
        )
        .unwrap();
    assert_eq!(entry.ticket, "PROJ-123");
    assert_eq!(entry.description, "Did some work");
    assert_eq!(entry.start, utc("2026-12-08 09:00:00"));
    assert_eq!(entry.end, Some(utc("2026-12-08 10:30:00")));
    assert!(!entry.is_running());
    assert_eq!(entry.duration_seconds(utc("2030-01-01 00:00:00")), 5400);

    let details = db.get_entry(entry.id).unwrap();
    assert_eq!(details.entry, entry);
    assert_eq!(details.project.unwrap().client_name, "Acme AB");
    assert_eq!(details.activity, None);
}

#[test]
fn a_manual_entry_must_end_after_it_starts() {
    let db = db();
    let nine = utc("2026-12-08 09:00:00");
    let eight = utc("2026-12-08 08:00:00");
    for end in [nine, eight] {
        assert_eq!(
            validation_message(db.create_entry(&EntryMeta::default(), nine, end)),
            "End must be after start."
        );
    }
}

#[test]
fn update_entry_keeps_running_and_finished_apart() {
    let mut db = db();
    let nine = utc("2026-12-08 09:00:00");
    let ten = utc("2026-12-08 10:00:00");
    let now = utc("2026-12-08 12:00:00");
    let finished = db.create_entry(&described("done"), nine, ten).unwrap();
    let running = db
        .start_timer(&described("going"), utc("2026-12-08 11:00:00"))
        .unwrap();
    let any = EntryMeta::default();

    assert_eq!(
        validation_message(db.update_entry(running.id, &any, nine, Some(ten), now)),
        "A running timer has no end time. Stop the timer first."
    );
    assert_eq!(
        validation_message(db.update_entry(finished.id, &any, nine, None, now)),
        "A finished entry needs an end time. Start a new timer instead."
    );
    assert_eq!(
        validation_message(db.update_entry(
            running.id,
            &any,
            utc("2026-12-08 12:00:01"),
            None,
            now
        )),
        "A running timer cannot start in the future."
    );
    assert_eq!(
        validation_message(db.update_entry(finished.id, &any, ten, Some(ten), now)),
        "End must be after start."
    );
    assert_not_found(
        db.update_entry(999, &any, nine, Some(ten), now),
        "entry",
        999,
    );

    // Nothing above changed anything.
    assert_eq!(db.get_entry(finished.id).unwrap().entry, finished);
    assert_eq!(db.get_entry(running.id).unwrap().entry, running);
}

#[test]
fn update_entry_changes_times_and_classification() {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let now = utc("2026-12-08 12:00:00");
    let finished = db
        .create_entry(
            &described("done"),
            utc("2026-12-08 09:00:00"),
            utc("2026-12-08 10:00:00"),
        )
        .unwrap();
    let running = db
        .start_timer(&described("going"), utc("2026-12-08 11:00:00"))
        .unwrap();

    let updated = db
        .update_entry(
            finished.id,
            &meta(Some(webshop.id), None, "", "OPS-9 | Fixed"),
            utc("2026-12-08 08:00:00"),
            Some(utc("2026-12-08 08:45:00")),
            now,
        )
        .unwrap();
    assert_eq!(updated.id, finished.id);
    assert_eq!(updated.project_id, Some(webshop.id));
    assert_eq!(
        (updated.ticket.as_str(), updated.description.as_str()),
        ("OPS-9", "Fixed")
    );
    assert_eq!(updated.duration_seconds(now), 2700);

    // The running entry's start may move, as long as it is not in the future.
    let moved = db
        .update_entry(running.id, &described("going"), now, None, now)
        .unwrap();
    assert_eq!(moved.start, now);
    assert!(moved.is_running());
    assert_eq!(db.running_entry().unwrap().unwrap().entry, moved);
}

#[test]
fn update_entry_meta_keeps_a_running_entry_running() {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let running = db
        .start_timer(&described("going"), utc("2026-12-08 11:00:00"))
        .unwrap();

    let updated = db
        .update_entry_meta(running.id, &meta(Some(webshop.id), None, "T-1", "renamed"))
        .unwrap();
    assert!(updated.is_running());
    assert_eq!(updated.start, running.start);
    assert_eq!(updated.project_id, Some(webshop.id));
    assert_eq!(updated.ticket, "T-1");
    assert_eq!(updated.description, "renamed");

    assert_not_found(
        db.update_entry_meta(999, &EntryMeta::default()),
        "entry",
        999,
    );
}

#[test]
fn update_entry_meta_keeps_the_times_of_a_finished_entry() {
    let db = db();
    let entry = db
        .create_entry(
            &described("done"),
            utc("2026-12-08 09:00:00"),
            utc("2026-12-08 10:00:00"),
        )
        .unwrap();
    let updated = db
        .update_entry_meta(entry.id, &described("renamed"))
        .unwrap();
    assert_eq!((updated.start, updated.end), (entry.start, entry.end));
    assert_eq!(updated.description, "renamed");
}

#[test]
fn deleting_an_entry() {
    let db = db();
    let entry = db
        .create_entry(
            &described("done"),
            utc("2026-12-08 09:00:00"),
            utc("2026-12-08 10:00:00"),
        )
        .unwrap();
    db.delete_entry(entry.id).unwrap();
    assert_not_found(db.get_entry(entry.id), "entry", entry.id);
    assert_not_found(db.delete_entry(entry.id), "entry", entry.id);
    assert_not_found(db.delete_entry(999), "entry", 999);
}

#[test]
fn list_entries_includes_from_and_excludes_to() {
    let db = db();
    let add = |start: &str, description: &str| {
        let start = utc(start);
        db.create_entry(
            &described(description),
            start,
            start + chrono::TimeDelta::minutes(30),
        )
        .unwrap()
    };
    add("2026-12-07 23:59:59", "before");
    add("2026-12-08 00:00:00", "at from");
    add("2026-12-08 12:00:00", "middle");
    add("2026-12-08 12:00:00", "middle, added later");
    add("2026-12-09 00:00:00", "at to");

    let listed = db
        .list_entries(utc("2026-12-08 00:00:00"), utc("2026-12-09 00:00:00"))
        .unwrap();
    let descriptions: Vec<&str> = listed
        .iter()
        .map(|e| e.entry.description.as_str())
        .collect();
    // Newest first; equal starts: higher id first.
    assert_eq!(descriptions, ["middle, added later", "middle", "at from"]);
}

#[test]
fn latest_entry_is_the_one_that_started_last() {
    let mut db = db();
    assert_eq!(db.latest_entry().unwrap(), None);

    let nine = utc("2026-12-08 09:00:00");
    let early = db
        .create_entry(&described("early"), nine, utc("2026-12-08 10:00:00"))
        .unwrap();
    assert_eq!(db.latest_entry().unwrap().unwrap().entry, early);

    db.create_entry(
        &described("earlier still"),
        utc("2026-12-07 09:00:00"),
        utc("2026-12-07 10:00:00"),
    )
    .unwrap();
    assert_eq!(db.latest_entry().unwrap().unwrap().entry, early);

    let running = db
        .start_timer(&described("running"), utc("2026-12-08 11:00:00"))
        .unwrap();
    assert_eq!(db.latest_entry().unwrap().unwrap().entry, running);
}

#[test]
fn has_entries_before_looks_at_the_start() {
    let db = db();
    let nine = utc("2026-12-08 09:00:00");
    assert!(!db.has_entries_before(nine).unwrap());

    db.create_entry(&described("work"), nine, utc("2026-12-08 10:00:00"))
        .unwrap();
    assert!(!db.has_entries_before(nine).unwrap());
    assert!(db.has_entries_before(utc("2026-12-08 09:00:01")).unwrap());
    assert!(!db.has_entries_before(utc("2026-12-08 08:59:59")).unwrap());
}

#[test]
fn list_entries_includes_the_running_entry() {
    let mut db = db();
    let running = db
        .start_timer(&described("going"), utc("2026-12-08 11:00:00"))
        .unwrap();
    let listed = db
        .list_entries(utc("2026-12-08 00:00:00"), utc("2026-12-09 00:00:00"))
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].entry, running);
}

#[test]
fn list_entries_for_dates_uses_the_local_date() {
    let db = db();
    let tz = plus_one();
    // 00:30 local time on the 8th.
    let start = utc("2026-12-07 23:30:00");
    let entry = db
        .create_entry(
            &described("late"),
            start,
            start + chrono::TimeDelta::hours(1),
        )
        .unwrap();

    let on_the_8th = db
        .list_entries_for_dates(date("2026-12-08"), date("2026-12-08"), &tz)
        .unwrap();
    assert_eq!(on_the_8th.len(), 1);
    assert_eq!(on_the_8th[0].entry, entry);

    let on_the_7th = db
        .list_entries_for_dates(date("2026-12-07"), date("2026-12-07"), &tz)
        .unwrap();
    assert!(on_the_7th.is_empty());

    let both = db
        .list_entries_for_dates(date("2026-12-07"), date("2026-12-08"), &tz)
        .unwrap();
    assert_eq!(both.len(), 1);

    let backwards = db
        .list_entries_for_dates(date("2026-12-08"), date("2026-12-07"), &tz)
        .unwrap();
    assert!(backwards.is_empty());
}

#[test]
fn list_entries_for_dates_has_exact_day_boundaries() {
    let db = db();
    let tz = plus_one();
    let add = |start: &str| {
        let start = local(start);
        db.create_entry(&described(""), start, start + chrono::TimeDelta::minutes(1))
            .unwrap()
            .id
    };
    add("2026-12-07 23:59");
    let first = add("2026-12-08 00:00");
    let last = add("2026-12-09 23:59");
    add("2026-12-10 00:00");

    let ids: Vec<i64> = db
        .list_entries_for_dates(date("2026-12-08"), date("2026-12-09"), &tz)
        .unwrap()
        .iter()
        .map(|e| e.entry.id)
        .collect();
    assert_eq!(ids, [last, first]);
}

// --- Grouping --------------------------------------------------------------

fn all_entries(db: &stund_core::Db) -> Vec<EntryDetails> {
    db.list_entries(utc("2000-01-01 00:00:00"), utc("2100-01-01 00:00:00"))
        .unwrap()
}

#[test]
fn entries_are_grouped_by_local_day_newest_first() {
    let db = db();
    let tz = plus_one();
    let add = |start: &str, end: &str, description: &str| {
        db.create_entry(&described(description), local(start), local(end))
            .unwrap();
    };
    add("2026-12-07 08:00", "2026-12-07 12:00", "monday");
    add("2026-12-08 09:00", "2026-12-08 10:20", "tuesday morning");
    add("2026-12-08 13:00", "2026-12-08 15:00", "tuesday afternoon");

    let entries = all_entries(&db);
    let now = local("2026-12-08 18:00");
    let groups = group_by_day(&entries, &tz, now);
    assert_eq!(groups.len(), 2);

    assert_eq!(groups[0].date, date("2026-12-08"));
    assert_eq!(groups[0].total_seconds, 4800 + 7200);
    let descriptions: Vec<&str> = groups[0]
        .entries
        .iter()
        .map(|e| e.entry.description.as_str())
        .collect();
    assert_eq!(descriptions, ["tuesday afternoon", "tuesday morning"]);

    assert_eq!(groups[1].date, date("2026-12-07"));
    assert_eq!(groups[1].total_seconds, 14_400);
    assert_eq!(groups[1].entries.len(), 1);

    assert_eq!(
        total_seconds(&entries, date("2026-12-07"), date("2026-12-08"), &tz, now),
        4800 + 7200 + 14_400
    );
    assert_eq!(
        total_seconds(&entries, date("2026-12-08"), date("2026-12-08"), &tz, now),
        4800 + 7200
    );
    assert_eq!(
        total_seconds(&entries, date("2026-12-09"), date("2026-12-31"), &tz, now),
        0
    );
}

#[test]
fn an_entry_across_midnight_belongs_to_the_day_it_started() {
    let db = db();
    let tz = plus_one();
    db.create_entry(
        &described("late"),
        local("2026-12-07 23:30"),
        local("2026-12-08 00:30"),
    )
    .unwrap();

    let entries = all_entries(&db);
    let groups = group_by_day(&entries, &tz, local("2026-12-08 18:00"));
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].date, date("2026-12-07"));
    assert_eq!(groups[0].total_seconds, 3600);
}

#[test]
fn a_running_entry_counts_up_to_now() {
    let mut db = db();
    let tz = plus_one();
    db.create_entry(
        &described("done"),
        local("2026-12-08 09:00"),
        local("2026-12-08 10:00"),
    )
    .unwrap();
    db.start_timer(&described("going"), local("2026-12-08 11:00"))
        .unwrap();

    let entries = all_entries(&db);
    let now = local("2026-12-08 11:42");
    let groups = group_by_day(&entries, &tz, now);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].total_seconds, 3600 + 42 * 60);
    assert_eq!(
        total_seconds(&entries, date("2026-12-08"), date("2026-12-08"), &tz, now),
        3600 + 42 * 60
    );
}

#[test]
fn grouping_nothing_gives_no_groups() {
    let groups = group_by_day(&[], &plus_one(), utc("2026-12-08 12:00:00"));
    assert!(groups.is_empty());
}

// --- Serialisation ---------------------------------------------------------

#[test]
fn a_running_entry_serialises_with_unix_seconds_and_camel_case() {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let programming = activity(&db, "Programmering");
    let start = utc("2026-12-08 09:00:00");
    db.start_timer(
        &meta(
            Some(webshop.id),
            Some(programming.id),
            "PROJ-123",
            "Did some work",
        ),
        start,
    )
    .unwrap();
    let running = db.running_entry().unwrap().unwrap();

    let json = serde_json::to_value(&running).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "entry": {
                "id": running.entry.id,
                "projectId": webshop.id,
                "activityId": programming.id,
                "ticket": "PROJ-123",
                "description": "Did some work",
                "start": start.timestamp(),
                "end": null,
            },
            "project": {
                "id": webshop.id,
                "name": "Webshop",
                "color": webshop.color,
                "clientId": webshop.client_id,
                "clientName": "Acme AB",
            },
            "activity": { "id": programming.id, "name": "Programmering" },
        })
    );
    assert!(json["entry"]["start"].is_number());
    assert_eq!(
        serde_json::from_value::<EntryDetails>(json).unwrap(),
        running
    );
}

#[test]
fn a_finished_unclassified_entry_round_trips_through_json() {
    let db = db();
    let entry = db
        .create_entry(
            &EntryMeta::default(),
            utc("2026-12-08 09:00:00"),
            utc("2026-12-08 10:00:00"),
        )
        .unwrap();
    let details = db.get_entry(entry.id).unwrap();
    let json = serde_json::to_value(&details).unwrap();
    assert_eq!(json["entry"]["end"], utc("2026-12-08 10:00:00").timestamp());
    assert!(json["project"].is_null());
    assert!(json["activity"].is_null());
    assert!(json["entry"]["projectId"].is_null());
    assert_eq!(
        serde_json::from_value::<EntryDetails>(json).unwrap(),
        details
    );

    let meta_json = serde_json::to_value(entry.meta()).unwrap();
    assert_eq!(
        meta_json,
        serde_json::json!({
            "projectId": null,
            "activityId": null,
            "ticket": "",
            "description": "",
        })
    );
}
