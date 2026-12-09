//! Helpers shared by the integration tests. Nothing here reads the clock or
//! the machine's time zone.
#![allow(dead_code)]

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Utc};
use stund_core::{Activity, Db, EntryMeta, Error, Project, Result};

/// An instant written as `"2026-12-08 09:00:00"` in UTC.
pub fn utc(text: &str) -> DateTime<Utc> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
        .unwrap()
        .and_utc()
}

/// An instant written as `"2026-12-08 09:00"` in the UTC+1 test time zone.
pub fn local(text: &str) -> DateTime<Utc> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M")
        .unwrap()
        .and_local_timezone(plus_one())
        .unwrap()
        .with_timezone(&Utc)
}

pub fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

/// The time zone used by the tests: a fixed UTC+1.
pub fn plus_one() -> FixedOffset {
    FixedOffset::east_opt(3600).unwrap()
}

pub fn db() -> Db {
    Db::open_in_memory().unwrap()
}

/// Creates the client if needed and a project under it.
pub fn project(db: &Db, client: &str, name: &str) -> Project {
    let client = match db
        .list_clients(true)
        .unwrap()
        .into_iter()
        .find(|c| c.name == client)
    {
        Some(existing) => existing,
        None => db.create_client(client).unwrap(),
    };
    db.create_project(client.id, name, None).unwrap()
}

pub fn activity(db: &Db, name: &str) -> Activity {
    db.list_activities(true)
        .unwrap()
        .into_iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("no activity named {name}"))
}

pub fn meta(
    project_id: Option<i64>,
    activity_id: Option<i64>,
    ticket: &str,
    description: &str,
) -> EntryMeta {
    EntryMeta {
        project_id,
        activity_id,
        ticket: ticket.to_owned(),
        description: description.to_owned(),
    }
}

/// A meta with only a description.
pub fn described(description: &str) -> EntryMeta {
    meta(None, None, "", description)
}

pub fn validation_message<T: std::fmt::Debug>(result: Result<T>) -> String {
    match result {
        Err(Error::Validation(message)) => message,
        other => panic!("expected a validation error, got {other:?}"),
    }
}

pub fn assert_not_found<T: std::fmt::Debug>(result: Result<T>, entity: &str, id: i64) {
    match result {
        Err(Error::NotFound {
            entity: found_entity,
            id: found_id,
        }) => assert_eq!((found_entity, found_id), (entity, id)),
        other => panic!("expected NotFound({entity} {id}), got {other:?}"),
    }
}
