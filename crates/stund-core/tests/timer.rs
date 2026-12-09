//! The live timer.

mod common;

use common::*;
use stund_core::Db;

#[test]
fn starting_on_an_empty_database_creates_a_running_entry() {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let programming = activity(&db, "Programmering");
    assert_eq!(db.running_entry().unwrap(), None);

    let now = utc("2026-12-08 09:00:00");
    let started = db
        .start_timer(
            &meta(
                Some(webshop.id),
                Some(programming.id),
                "PROJ-123",
                "Did some work",
            ),
            now,
        )
        .unwrap();
    assert!(started.is_running());
    assert_eq!(started.start, now);

    let running = db.running_entry().unwrap().unwrap();
    assert_eq!(running.entry, started);
    let project = running.project.unwrap();
    assert_eq!(
        (project.name.as_str(), project.client_name.as_str()),
        ("Webshop", "Acme AB")
    );
    assert_eq!(project.color, webshop.color);
    assert_eq!(project.client_id, webshop.client_id);
    assert_eq!(running.activity.unwrap().name, "Programmering");
}

#[test]
fn sub_second_instants_are_truncated() {
    let mut db = db();
    let now = utc("2026-12-08 09:00:00") + chrono::TimeDelta::milliseconds(750);
    let started = db.start_timer(&described("a"), now).unwrap();
    assert_eq!(started.start, utc("2026-12-08 09:00:00"));
}

#[test]
fn starting_while_running_stops_the_old_entry_at_now() {
    let mut db = db();
    let first = db
        .start_timer(&described("first"), utc("2026-12-08 09:00:00"))
        .unwrap();
    let now = utc("2026-12-08 10:20:00");
    let second = db.start_timer(&described("second"), now).unwrap();

    let first = db.get_entry(first.id).unwrap().entry;
    assert_eq!(first.end, Some(now));
    assert_eq!(second.start, now);
    assert!(second.is_running());

    let all = db
        .list_entries(utc("2026-12-01 00:00:00"), utc("2027-01-01 00:00:00"))
        .unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all.iter().filter(|e| e.entry.is_running()).count(), 1);
    assert_eq!(db.running_entry().unwrap().unwrap().entry.id, second.id);
}

#[test]
fn an_invalid_start_leaves_the_running_timer_alone() {
    let mut db = db();
    let first = db
        .start_timer(&described("first"), utc("2026-12-08 09:00:00"))
        .unwrap();
    let unknown_project = meta(Some(999), None, "", "second");
    assert_not_found(
        db.start_timer(&unknown_project, utc("2026-12-08 10:00:00")),
        "project",
        999,
    );
    assert_eq!(db.running_entry().unwrap().unwrap().entry, first);
}

#[test]
fn stopping_with_nothing_running_changes_nothing() {
    let mut db = db();
    assert_eq!(db.stop_timer(utc("2026-12-08 09:00:00")).unwrap(), None);
    let all = db
        .list_entries(utc("2000-01-01 00:00:00"), utc("2100-01-01 00:00:00"))
        .unwrap();
    assert!(all.is_empty());
}

#[test]
fn stopping_ends_the_entry_at_now() {
    let mut db = db();
    let started = db
        .start_timer(&described("work"), utc("2026-12-08 09:00:00"))
        .unwrap();
    let stopped = db.stop_timer(utc("2026-12-08 10:20:00")).unwrap().unwrap();
    assert_eq!(stopped.id, started.id);
    assert_eq!(stopped.end, Some(utc("2026-12-08 10:20:00")));
    assert_eq!(stopped.duration_seconds(utc("2030-01-01 00:00:00")), 4800);
    assert_eq!(db.running_entry().unwrap(), None);
}

#[test]
fn stopping_before_the_start_gives_a_zero_length_entry() {
    let mut db = db();
    let start = utc("2026-12-08 09:00:00");
    db.start_timer(&described("work"), start).unwrap();
    // The clock was moved back.
    let stopped = db.stop_timer(utc("2026-12-08 08:00:00")).unwrap().unwrap();
    assert_eq!(stopped.end, Some(start));
    assert_eq!(stopped.duration_seconds(start), 0);
}

#[test]
fn discarding_removes_the_running_entry() {
    let mut db = db();
    let finished = db
        .create_entry(
            &described("done"),
            utc("2026-12-08 07:00:00"),
            utc("2026-12-08 08:00:00"),
        )
        .unwrap();
    let running = db
        .start_timer(&described("work"), utc("2026-12-08 09:00:00"))
        .unwrap();

    assert!(db.discard_timer().unwrap());
    assert!(!db.discard_timer().unwrap());
    assert_eq!(db.running_entry().unwrap(), None);
    assert_not_found(db.get_entry(running.id), "entry", running.id);
    assert!(db.get_entry(finished.id).is_ok());
}

#[test]
fn continuing_copies_the_classification() {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    let meeting = activity(&db, "Möte");
    let source = db
        .create_entry(
            &meta(Some(webshop.id), Some(meeting.id), "PROJ-123", "Standup"),
            utc("2026-12-08 09:00:00"),
            utc("2026-12-08 09:30:00"),
        )
        .unwrap();

    let now = utc("2026-12-09 09:00:00");
    let continued = db.continue_entry(source.id, now).unwrap();
    assert_ne!(continued.id, source.id);
    assert_eq!(continued.meta(), source.meta());
    assert_eq!(continued.start, now);
    assert!(continued.is_running());
    assert_eq!(db.get_entry(source.id).unwrap().entry, source);

    assert_not_found(db.continue_entry(999, now), "entry", 999);
}

#[test]
fn the_running_timer_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.sqlite3");
    let started = {
        let mut db = Db::open(&path).unwrap();
        db.start_timer(&described("work"), utc("2026-12-08 09:00:00"))
            .unwrap()
    };

    let mut db = Db::open(&path).unwrap();
    let running = db.running_entry().unwrap().unwrap();
    assert_eq!(running.entry, started);
    assert_eq!(
        running.entry.duration_seconds(utc("2026-12-08 09:42:17")),
        2537
    );

    let stopped = db.stop_timer(utc("2026-12-08 10:00:00")).unwrap().unwrap();
    assert_eq!(stopped.duration_seconds(utc("2026-12-08 10:00:00")), 3600);
}
