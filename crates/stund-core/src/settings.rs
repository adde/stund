//! Key/value settings stored in the database.

use rusqlite::OptionalExtension;

use crate::db::Db;
use crate::error::Result;

/// Id of the activity preselected for new entries and exported for entries without one.
pub const DEFAULT_ACTIVITY_ID: &str = "default_activity_id";
/// Directory the export dialog opened in last time.
pub const LAST_EXPORT_DIR: &str = "last_export_dir";

impl Db {
    /// The stored value, or `None` when the key has never been set.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let value = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value)
    }

    /// Inserts the key or overwrites its value.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    /// Removes the key. Removing a key that is not set is not an error.
    pub fn delete_setting(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_key_is_none() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_setting("nope").unwrap(), None);
    }

    #[test]
    fn set_then_get_round_trips_and_overwrites() {
        let db = Db::open_in_memory().unwrap();
        db.set_setting(LAST_EXPORT_DIR, "/tmp/a").unwrap();
        assert_eq!(
            db.get_setting(LAST_EXPORT_DIR).unwrap().as_deref(),
            Some("/tmp/a")
        );
        db.set_setting(LAST_EXPORT_DIR, "/tmp/b").unwrap();
        assert_eq!(
            db.get_setting(LAST_EXPORT_DIR).unwrap().as_deref(),
            Some("/tmp/b")
        );
    }

    #[test]
    fn delete_removes_the_key_and_tolerates_a_missing_one() {
        let db = Db::open_in_memory().unwrap();
        db.set_setting("k", "v").unwrap();
        db.delete_setting("k").unwrap();
        assert_eq!(db.get_setting("k").unwrap(), None);
        db.delete_setting("k").unwrap();
    }
}
