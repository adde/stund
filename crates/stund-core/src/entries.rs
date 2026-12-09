//! Time entries: creating, editing, deleting, listing and grouping by day.

use chrono::{DateTime, Days, NaiveDate, TimeDelta, TimeZone, Utc};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::db::{Db, SQL_NOW};
use crate::error::{Error, Result};
use crate::model::{ActivityRef, EntryDetails, EntryMeta, ProjectRef, TimeEntry};
use crate::timeutil::{local_date, start_of_day_utc};

/// Longest allowed description, in characters.
const MAX_DESCRIPTION_CHARS: usize = 500;
/// Longest allowed ticket number, in characters.
const MAX_TICKET_CHARS: usize = 50;
/// Separates ticket and description when both are typed into one field.
const PIPE: &str = " | ";

/// Selects every column of [`EntryDetails`]. Callers append `WHERE` and
/// `ORDER BY`.
const SELECT_DETAILS: &str = "
    SELECT e.id, e.project_id, e.activity_id, e.ticket, e.description, e.start_ts, e.end_ts,
           p.name AS project_name, p.color AS project_color,
           p.client_id AS client_id, c.name AS client_name,
           a.name AS activity_name
      FROM time_entries e
      LEFT JOIN projects   p ON p.id = e.project_id
      LEFT JOIN clients    c ON c.id = p.client_id
      LEFT JOIN activities a ON a.id = e.activity_id";

/// Newest start first; ties: higher id first.
const NEWEST_FIRST: &str = "ORDER BY e.start_ts DESC, e.id DESC";

fn instant_from_column(seconds: i64, column: usize) -> rusqlite::Result<DateTime<Utc>> {
    DateTime::from_timestamp(seconds, 0)
        .ok_or(rusqlite::Error::IntegralValueOutOfRange(column, seconds))
}

fn details_from_row(row: &Row<'_>) -> rusqlite::Result<EntryDetails> {
    let project_id: Option<i64> = row.get("project_id")?;
    let activity_id: Option<i64> = row.get("activity_id")?;
    let start = instant_from_column(row.get("start_ts")?, 5)?;
    let end = match row.get::<_, Option<i64>>("end_ts")? {
        Some(seconds) => Some(instant_from_column(seconds, 6)?),
        None => None,
    };

    let project = match project_id {
        Some(id) => Some(ProjectRef {
            id,
            name: row.get("project_name")?,
            color: row.get("project_color")?,
            client_id: row.get("client_id")?,
            client_name: row.get("client_name")?,
        }),
        None => None,
    };
    let activity = match activity_id {
        Some(id) => Some(ActivityRef {
            id,
            name: row.get("activity_name")?,
        }),
        None => None,
    };

    Ok(EntryDetails {
        entry: TimeEntry {
            id: row.get("id")?,
            project_id,
            activity_id,
            ticket: row.get("ticket")?,
            description: row.get("description")?,
            start,
            end,
        },
        project,
        activity,
    })
}

/// Drops the sub-second part: only whole seconds are stored.
pub(crate) fn whole_seconds(t: DateTime<Utc>) -> DateTime<Utc> {
    DateTime::from_timestamp(t.timestamp(), 0).unwrap_or(t)
}

pub(crate) fn not_found(id: i64) -> Error {
    Error::NotFound {
        entity: "entry",
        id,
    }
}

pub(crate) fn load_details(conn: &Connection, id: i64) -> Result<EntryDetails> {
    conn.query_row(
        &format!("{SELECT_DETAILS} WHERE e.id = ?1"),
        [id],
        details_from_row,
    )
    .optional()?
    .ok_or_else(|| not_found(id))
}

pub(crate) fn load_running(conn: &Connection) -> Result<Option<EntryDetails>> {
    let running = conn
        .query_row(
            &format!("{SELECT_DETAILS} WHERE e.end_ts IS NULL"),
            [],
            details_from_row,
        )
        .optional()?;
    Ok(running)
}

/// Inserts an entry and returns its id. `meta` must already be normalised.
pub(crate) fn insert_entry(
    conn: &Connection,
    meta: &EntryMeta,
    start: DateTime<Utc>,
    end: Option<DateTime<Utc>>,
) -> Result<i64> {
    conn.execute(
        &format!(
            "INSERT INTO time_entries
                 (project_id, activity_id, ticket, description, start_ts, end_ts,
                  created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, {SQL_NOW}, {SQL_NOW})"
        ),
        params![
            meta.project_id,
            meta.activity_id,
            meta.ticket,
            meta.description,
            start.timestamp(),
            end.map(|t| t.timestamp()),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

impl Db {
    /// Cleans up the classification of an entry the way every write does, so
    /// the GUI can preview the result:
    ///
    /// 1. Newlines and tabs in the description become spaces; it is trimmed.
    /// 2. The ticket is trimmed and its whitespace collapsed.
    /// 3. With an empty ticket, a description of the form `TICKET | text` is
    ///    split at the first ` | ` (the ttsync convention).
    /// 4. The project and activity, when given, must exist. Archived ones are
    ///    accepted.
    pub fn normalize_meta(&self, meta: &EntryMeta) -> Result<EntryMeta> {
        let mut description = meta
            .description
            .replace(['\n', '\r', '\t'], " ")
            .trim()
            .to_owned();
        if description.chars().count() > MAX_DESCRIPTION_CHARS {
            return Err(Error::validation(format!(
                "Description cannot be longer than {MAX_DESCRIPTION_CHARS} characters."
            )));
        }

        let mut ticket = collapse_whitespace(&meta.ticket);
        if ticket.chars().count() > MAX_TICKET_CHARS {
            return Err(Error::validation(format!(
                "Ticket number cannot be longer than {MAX_TICKET_CHARS} characters."
            )));
        }

        if ticket.is_empty()
            && let Some((left, right)) = description.split_once(PIPE)
        {
            let left = collapse_whitespace(left);
            if !left.is_empty() && left.chars().count() <= MAX_TICKET_CHARS {
                let right = right.trim().to_owned();
                ticket = left;
                description = right;
            }
        }

        if let Some(id) = meta.project_id {
            self.get_project(id)?;
        }
        if let Some(id) = meta.activity_id {
            self.get_activity(id)?;
        }

        Ok(EntryMeta {
            project_id: meta.project_id,
            activity_id: meta.activity_id,
            ticket,
            description,
        })
    }

    /// Adds a finished entry by hand.
    pub fn create_entry(
        &self,
        meta: &EntryMeta,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<TimeEntry> {
        let meta = self.normalize_meta(meta)?;
        let (start, end) = (whole_seconds(start), whole_seconds(end));
        if end <= start {
            return Err(Error::validation("End must be after start."));
        }
        let id = insert_entry(&self.conn, &meta, start, Some(end))?;
        Ok(load_details(&self.conn, id)?.entry)
    }

    /// Changes classification only. Works on running and finished entries.
    pub fn update_entry_meta(&self, id: i64, meta: &EntryMeta) -> Result<TimeEntry> {
        load_details(&self.conn, id)?;
        let meta = self.normalize_meta(meta)?;
        self.conn.execute(
            &format!(
                "UPDATE time_entries
                    SET project_id = ?1, activity_id = ?2, ticket = ?3, description = ?4,
                        updated_at = {SQL_NOW}
                  WHERE id = ?5"
            ),
            params![
                meta.project_id,
                meta.activity_id,
                meta.ticket,
                meta.description,
                id
            ],
        )?;
        Ok(load_details(&self.conn, id)?.entry)
    }

    /// Changes everything. `end` must be `None` for the running entry and
    /// `Some` for a finished one: a finished entry cannot be turned back into
    /// a running one, and the running one is ended with `stop_timer`.
    pub fn update_entry(
        &mut self,
        id: i64,
        meta: &EntryMeta,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<TimeEntry> {
        let meta = self.normalize_meta(meta)?;
        let start = whole_seconds(start);
        let end = end.map(whole_seconds);

        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = load_details(&tx, id)?.entry;
        match (current.is_running(), end) {
            (true, Some(_)) => {
                return Err(Error::validation(
                    "A running timer has no end time. Stop the timer first.",
                ));
            }
            (true, None) => {
                if start > now {
                    return Err(Error::validation(
                        "A running timer cannot start in the future.",
                    ));
                }
            }
            (false, None) => {
                return Err(Error::validation(
                    "A finished entry needs an end time. Start a new timer instead.",
                ));
            }
            (false, Some(end)) => {
                if end <= start {
                    return Err(Error::validation("End must be after start."));
                }
            }
        }
        tx.execute(
            &format!(
                "UPDATE time_entries
                    SET project_id = ?1, activity_id = ?2, ticket = ?3, description = ?4,
                        start_ts = ?5, end_ts = ?6, updated_at = {SQL_NOW}
                  WHERE id = ?7"
            ),
            params![
                meta.project_id,
                meta.activity_id,
                meta.ticket,
                meta.description,
                start.timestamp(),
                end.map(|t| t.timestamp()),
                id
            ],
        )?;
        let updated = load_details(&tx, id)?.entry;
        tx.commit()?;
        Ok(updated)
    }

    pub fn delete_entry(&self, id: i64) -> Result<()> {
        let deleted = self
            .conn
            .execute("DELETE FROM time_entries WHERE id = ?1", [id])?;
        if deleted == 0 {
            return Err(not_found(id));
        }
        Ok(())
    }

    pub fn get_entry(&self, id: i64) -> Result<EntryDetails> {
        load_details(&self.conn, id)
    }

    /// Entries with `from <= start < to`, newest start first (ties: higher id
    /// first). Includes the running entry if its start is in range.
    pub fn list_entries(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<EntryDetails>> {
        let entries = self
            .conn
            .prepare(&format!(
                "{SELECT_DETAILS} WHERE e.start_ts >= ?1 AND e.start_ts < ?2 {NEWEST_FIRST}"
            ))?
            .query_map([ceil_seconds(from), ceil_seconds(to)], details_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(entries)
    }

    /// The entry with the latest start, running or not.
    pub fn latest_entry(&self) -> Result<Option<EntryDetails>> {
        let latest = self
            .conn
            .query_row(
                &format!("{SELECT_DETAILS} {NEWEST_FIRST} LIMIT 1"),
                [],
                details_from_row,
            )
            .optional()?;
        Ok(latest)
    }

    /// Whether any entry started before `t`. Lets a list that shows recent
    /// entries offer to load older ones only when there are some.
    pub fn has_entries_before(&self, t: DateTime<Utc>) -> Result<bool> {
        let found = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM time_entries WHERE start_ts < ?1)",
            [ceil_seconds(t)],
            |row| row.get(0),
        )?;
        Ok(found)
    }

    /// Entries whose local start date is within `first..=last`, newest first.
    pub fn list_entries_for_dates<Tz: TimeZone>(
        &self,
        first: NaiveDate,
        last: NaiveDate,
        tz: &Tz,
    ) -> Result<Vec<EntryDetails>> {
        if first > last {
            return Ok(Vec::new());
        }
        // Query a slightly wider range of instants, then keep exactly the
        // entries whose local date matches. This stays correct on days where
        // the clock is moved across midnight.
        let margin = TimeDelta::hours(25);
        let after_last = last.checked_add_days(Days::new(1)).unwrap_or(last);
        let from = start_of_day_utc(first, tz)
            .checked_sub_signed(margin)
            .unwrap_or(DateTime::<Utc>::MIN_UTC);
        let to = start_of_day_utc(after_last, tz)
            .checked_add_signed(margin)
            .unwrap_or(DateTime::<Utc>::MAX_UTC);

        let mut entries = self.list_entries(from, to)?;
        entries.retain(|details| {
            let date = local_date(details.entry.start, tz);
            first <= date && date <= last
        });
        Ok(entries)
    }
}

/// Trims and collapses every run of whitespace to one space.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Unix seconds of `t`, rounded up, so that range bounds with a sub-second
/// part compare correctly against stored whole seconds.
fn ceil_seconds(t: DateTime<Utc>) -> i64 {
    if t.timestamp_subsec_nanos() > 0 {
        t.timestamp().saturating_add(1)
    } else {
        t.timestamp()
    }
}

/// The entries of one local calendar day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayGroup<'a> {
    pub date: NaiveDate,
    /// Sum of the entries' durations; a running entry is counted up to `now`.
    pub total_seconds: i64,
    /// Same order as the input.
    pub entries: Vec<&'a EntryDetails>,
}

/// Groups by local start date. Expects input sorted newest first and returns
/// days newest first. An entry belongs entirely to the day it started on.
pub fn group_by_day<'a, Tz: TimeZone>(
    entries: &'a [EntryDetails],
    tz: &Tz,
    now: DateTime<Utc>,
) -> Vec<DayGroup<'a>> {
    let mut groups: Vec<DayGroup<'a>> = Vec::new();
    for details in entries {
        let date = local_date(details.entry.start, tz);
        let seconds = details.entry.duration_seconds(now);
        match groups.iter_mut().find(|group| group.date == date) {
            Some(group) => {
                group.total_seconds += seconds;
                group.entries.push(details);
            }
            None => groups.push(DayGroup {
                date,
                total_seconds: seconds,
                entries: vec![details],
            }),
        }
    }
    groups.sort_by_key(|group| std::cmp::Reverse(group.date));
    groups
}

/// Sum of durations of entries whose local start date is in `first..=last`.
pub fn total_seconds<Tz: TimeZone>(
    entries: &[EntryDetails],
    first: NaiveDate,
    last: NaiveDate,
    tz: &Tz,
    now: DateTime<Utc>,
) -> i64 {
    entries
        .iter()
        .filter(|details| {
            let date = local_date(details.entry.start, tz);
            first <= date && date <= last
        })
        .map(|details| details.entry.duration_seconds(now))
        .sum()
}
