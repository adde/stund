//! CSV export: the golden file and the cases around it.

mod common;

use common::*;
use stund_core::export::{write_csv, write_csv_file};
use stund_core::{Db, EntryMeta, ExportRow, SkipReason};

/// The expected export, byte for byte.
const GOLDEN: &[u8] = include_bytes!("fixtures/export_golden.csv");

fn csv_bytes(rows: &[ExportRow]) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_csv(rows, &mut bytes).unwrap();
    bytes
}

fn csv_string(rows: &[ExportRow]) -> String {
    String::from_utf8(csv_bytes(rows)).unwrap()
}

/// The fixture from the export specification, in the UTC+1 test time zone.
fn golden_fixture() -> Db {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop").id;
    let intranet = project(&db, "Nordic \"Fika\" Co", "Intranät").id;
    let programming = activity(&db, "Programmering").id;
    let meeting = activity(&db, "Möte").id;

    let add = |meta: EntryMeta, start: &str, end: &str| {
        db.create_entry(&meta, local(start), local(end)).unwrap();
    };
    add(
        meta(
            Some(webshop),
            Some(programming),
            "PROJ-123",
            "Did some work",
        ),
        "2026-12-08 09:00",
        "2026-12-08 10:20",
    );
    add(
        meta(Some(webshop), Some(meeting), "", "Standup, planning"),
        "2026-12-08 13:00",
        "2026-12-08 13:30",
    );
    add(
        meta(Some(intranet), None, "", "Said \"hej\""),
        "2026-12-07 08:00",
        "2026-12-07 12:00",
    );
    add(
        meta(Some(webshop), Some(programming), "OPS-9", ""),
        "2026-12-07 23:30",
        "2026-12-08 00:30",
    );
    add(
        meta(None, Some(programming), "", "Unsorted"),
        "2026-12-08 15:00",
        "2026-12-08 15:45",
    );
    add(
        meta(Some(webshop), Some(programming), "", "Outside range"),
        "2026-12-06 10:00",
        "2026-12-06 11:00",
    );
    db.start_timer(
        &meta(Some(webshop), Some(programming), "", "In progress"),
        local("2026-12-08 16:00"),
    )
    .unwrap();
    db
}

#[test]
fn the_fixture_file_has_lf_line_endings_and_no_bom() {
    assert!(!GOLDEN.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(!GOLDEN.contains(&b'\r'));
    assert_eq!(GOLDEN.last(), Some(&b'\n'));
    assert_eq!(GOLDEN.iter().filter(|b| **b == b'\n').count(), 5);
}

#[test]
fn golden_file_matches_byte_for_byte() {
    let db = golden_fixture();
    let report = db
        .build_export(date("2026-12-07"), date("2026-12-08"), &plus_one())
        .unwrap();

    let bytes = csv_bytes(&report.rows);
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        String::from_utf8_lossy(GOLDEN)
    );
    assert_eq!(bytes, GOLDEN);

    assert_eq!(report.first, date("2026-12-07"));
    assert_eq!(report.last, date("2026-12-08"));
    assert_eq!(report.rows.len(), 4);
    assert_eq!(report.total_half_hours(), 14);
    assert_eq!(report.total_seconds(), 24_600);

    let skipped: Vec<(&str, SkipReason)> = report
        .skipped
        .iter()
        .map(|s| (s.entry.entry.description.as_str(), s.reason))
        .collect();
    assert_eq!(
        skipped,
        [
            ("In progress", SkipReason::Running),
            ("Unsorted", SkipReason::NoProject),
        ]
    );
}

#[test]
fn start_after_end_is_rejected() {
    let db = db();
    assert_eq!(
        validation_message(db.build_export(date("2026-12-09"), date("2026-12-08"), &plus_one())),
        "The start date must not be after the end date."
    );
}

#[test]
fn the_date_is_the_local_date_of_the_start() {
    let db = db();
    let webshop = project(&db, "Acme AB", "Webshop").id;
    let start = utc("2026-12-07 23:30:00");
    db.create_entry(
        &meta(Some(webshop), None, "", ""),
        start,
        start + chrono::TimeDelta::minutes(30),
    )
    .unwrap();

    let report = db
        .build_export(date("2026-12-08"), date("2026-12-08"), &plus_one())
        .unwrap();
    assert_eq!(report.rows.len(), 1);
    assert_eq!(report.rows[0].date, date("2026-12-08"));
    assert_eq!(report.rows[0].fields()[0], "2026-12-08");

    let day_before = db
        .build_export(date("2026-12-07"), date("2026-12-07"), &plus_one())
        .unwrap();
    assert!(day_before.rows.is_empty());
}

/// A database with one entry on 2026-12-08 that has a project but no activity.
fn one_entry_without_activity() -> Db {
    let db = db();
    let webshop = project(&db, "Acme AB", "Webshop").id;
    db.create_entry(
        &meta(Some(webshop), None, "", ""),
        local("2026-12-08 09:00"),
        local("2026-12-08 10:00"),
    )
    .unwrap();
    db
}

fn exported_activity(db: &Db) -> String {
    let report = db
        .build_export(date("2026-12-08"), date("2026-12-08"), &plus_one())
        .unwrap();
    assert_eq!(report.rows.len(), 1);
    report.rows[0].activity.clone()
}

#[test]
fn an_entry_without_activity_gets_the_default_activity() {
    let db = one_entry_without_activity();
    assert_eq!(exported_activity(&db), "Programmering");

    db.set_default_activity(activity(&db, "Möte").id).unwrap();
    assert_eq!(exported_activity(&db), "Möte");
}

#[test]
fn without_a_default_activity_the_fallback_is_programmering() {
    let db = one_entry_without_activity();
    let default = db.default_activity().unwrap().unwrap();
    db.rename_activity(default.id, "Utveckling").unwrap();
    assert_eq!(exported_activity(&db), "Utveckling");

    db.delete_setting("default_activity_id").unwrap();
    assert_eq!(exported_activity(&db), "Programmering");
}

#[test]
fn archived_projects_and_clients_are_exported() {
    let db = db();
    let webshop = project(&db, "Acme AB", "Webshop");
    db.create_entry(
        &meta(Some(webshop.id), None, "", "Old work"),
        local("2026-12-08 09:00"),
        local("2026-12-08 10:00"),
    )
    .unwrap();
    db.set_project_archived(webshop.id, true).unwrap();
    db.set_client_archived(webshop.client_id, true).unwrap();

    let report = db
        .build_export(date("2026-12-08"), date("2026-12-08"), &plus_one())
        .unwrap();
    assert!(report.skipped.is_empty());
    assert_eq!(
        csv_string(&report.rows).lines().nth(1).unwrap(),
        "2026-12-08,Normal,1,Acme AB,Webshop,Programmering,,Old work"
    );
}

#[test]
fn a_zero_second_entry_exports_zero_hours() {
    let mut db = db();
    let webshop = project(&db, "Acme AB", "Webshop").id;
    let instant = local("2026-12-08 09:00");
    db.start_timer(&meta(Some(webshop), None, "", "Blink"), instant)
        .unwrap();
    db.stop_timer(instant).unwrap();

    let report = db
        .build_export(date("2026-12-08"), date("2026-12-08"), &plus_one())
        .unwrap();
    assert_eq!(report.rows.len(), 1);
    assert_eq!((report.rows[0].seconds, report.rows[0].half_hours), (0, 0));
    assert_eq!(
        csv_string(&report.rows).lines().nth(1).unwrap(),
        "2026-12-08,Normal,0,Acme AB,Webshop,Programmering,,Blink"
    );
}

#[test]
fn an_empty_range_writes_only_the_header() {
    let db = golden_fixture();
    let report = db
        .build_export(date("2026-11-01"), date("2026-11-30"), &plus_one())
        .unwrap();
    assert!(report.rows.is_empty());
    assert!(report.skipped.is_empty());
    assert_eq!((report.total_seconds(), report.total_half_hours()), (0, 0));
    assert_eq!(
        csv_string(&report.rows),
        "Datum,Artikel,Tid (timmar),Kund,Projekt,Aktivitet,Ärendenummer,Beskrivning\n"
    );
}

#[test]
fn each_entry_is_rounded_on_its_own() {
    let db = db();
    let webshop = project(&db, "Acme AB", "Webshop").id;
    for start in ["2026-12-08 09:00", "2026-12-08 10:00"] {
        let start = local(start);
        db.create_entry(
            &meta(Some(webshop), None, "", ""),
            start,
            start + chrono::TimeDelta::minutes(10),
        )
        .unwrap();
    }
    let report = db
        .build_export(date("2026-12-08"), date("2026-12-08"), &plus_one())
        .unwrap();
    // Two entries of ten minutes are two half hours, not one.
    assert_eq!(report.total_half_hours(), 2);
    assert_eq!(report.total_seconds(), 1200);
}

#[test]
fn writing_a_file_replaces_it_and_leaves_no_temporary_file() {
    let db = golden_fixture();
    let report = db
        .build_export(date("2026-12-07"), date("2026-12-08"), &plus_one())
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("time-entries.csv");
    std::fs::write(&path, "old content that is longer than nothing").unwrap();

    write_csv_file(&report.rows, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), GOLDEN);

    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["time-entries.csv"]);
}

#[test]
fn writing_to_a_missing_directory_fails_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing").join("time-entries.csv");
    assert!(matches!(
        write_csv_file(&[], &path),
        Err(stund_core::Error::Io(_))
    ));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
