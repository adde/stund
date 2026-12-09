//! The live timer. The timer is not a process: the running entry is the row
//! without an end, and elapsed time is always `now − start`.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, TransactionBehavior, params};

use crate::db::{Db, SQL_NOW};
use crate::entries::{insert_entry, load_details, load_running, whole_seconds};
use crate::error::Result;
use crate::model::{EntryDetails, EntryMeta, TimeEntry};

/// Ends the running entry, if any, at `now` — or at its own start if the
/// clock has been moved back past it. Returns the id of the stopped entry.
fn stop_running(conn: &Connection, now: DateTime<Utc>) -> Result<Option<i64>> {
    let Some(running) = load_running(conn)? else {
        return Ok(None);
    };
    conn.execute(
        &format!(
            "UPDATE time_entries
                SET end_ts = MAX(?1, start_ts), updated_at = {SQL_NOW}
              WHERE id = ?2"
        ),
        params![now.timestamp(), running.entry.id],
    )?;
    Ok(Some(running.entry.id))
}

impl Db {
    /// The entry that has no end, if there is one.
    pub fn running_entry(&self) -> Result<Option<EntryDetails>> {
        load_running(&self.conn)
    }

    /// Stops the running entry (if any) at `now`, then inserts a new running
    /// entry starting at `now`. One transaction.
    pub fn start_timer(&mut self, meta: &EntryMeta, now: DateTime<Utc>) -> Result<TimeEntry> {
        let meta = self.normalize_meta(meta)?;
        let now = whole_seconds(now);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        stop_running(&tx, now)?;
        let id = insert_entry(&tx, &meta, now, None)?;
        let started = load_details(&tx, id)?.entry;
        tx.commit()?;
        Ok(started)
    }

    /// Returns the stopped entry, or `None` if nothing was running.
    pub fn stop_timer(&mut self, now: DateTime<Utc>) -> Result<Option<TimeEntry>> {
        let now = whole_seconds(now);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let stopped = match stop_running(&tx, now)? {
            Some(id) => Some(load_details(&tx, id)?.entry),
            None => None,
        };
        tx.commit()?;
        Ok(stopped)
    }

    /// Deletes the running entry. Returns whether there was one.
    pub fn discard_timer(&mut self) -> Result<bool> {
        let deleted = self
            .conn
            .execute("DELETE FROM time_entries WHERE end_ts IS NULL", [])?;
        Ok(deleted > 0)
    }

    /// `start_timer` with the classification copied from an existing entry.
    pub fn continue_entry(&mut self, id: i64, now: DateTime<Utc>) -> Result<TimeEntry> {
        let meta = self.get_entry(id)?.entry.meta();
        self.start_timer(&meta, now)
    }
}
