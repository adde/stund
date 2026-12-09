//! Opening the database file: location, pragmas and migrations.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use directories::ProjectDirs;
use rusqlite::{Connection, TransactionBehavior};

use crate::error::{Error, Result};

/// Environment variable that overrides the location of the database file.
pub const DB_ENV_VAR: &str = "STUND_DB";
/// File name of the database inside the data directory.
pub const DB_FILE_NAME: &str = "stund.sqlite3";

/// SQL expression for "now" as unix seconds. Only used for the bookkeeping
/// columns `created_at` and `updated_at`, which no logic reads.
pub(crate) const SQL_NOW: &str = "CAST(strftime('%s', 'now') AS INTEGER)";

/// How long a connection waits for another process to release its lock.
const BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

/// Every schema migration, in order. Migration `n` (1-based) brings the
/// database to `user_version == n`. A migration that has shipped is never
/// edited; schema changes are new files.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/001_initial.sql"),
    include_str!("migrations/002_tidig_ids.sql"),
];

/// Path of the database file.
///
/// 1. The `STUND_DB` environment variable, if set and non-empty.
/// 2. Otherwise `<data dir>/stund.sqlite3`.
///
/// Creates the containing directory if it is missing. Does not open the file.
pub fn default_db_path() -> Result<PathBuf> {
    let path = db_path_for(std::env::var_os(DB_ENV_VAR))?;
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    Ok(path)
}

/// The decision behind [`default_db_path`], without touching the file system.
fn db_path_for(env_override: Option<OsString>) -> Result<PathBuf> {
    if let Some(value) = env_override
        && !value.is_empty()
    {
        return Ok(PathBuf::from(value));
    }
    let dirs = ProjectDirs::from("", "", "stund").ok_or_else(|| {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "could not determine the home directory",
        ))
    })?;
    Ok(dirs.data_dir().join(DB_FILE_NAME))
}

/// A handle to the database. Each module adds its own `impl Db` block.
pub struct Db {
    pub(crate) conn: Connection,
}

impl std::fmt::Debug for Db {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Db")
            .field("path", &self.conn.path())
            .finish()
    }
}

impl Db {
    /// Opens or creates the file, applies pragmas, runs pending migrations.
    pub fn open(path: &Path) -> Result<Db> {
        Db::open_with_migrations(path, MIGRATIONS)
    }

    /// Same, in memory. Used by every test.
    pub fn open_in_memory() -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        Db::prepare(conn, None, MIGRATIONS)
    }

    /// `open(&default_db_path()?)`.
    pub fn open_default() -> Result<Db> {
        Db::open(&default_db_path()?)
    }

    /// [`Db::open`] with a custom migration list, so tests can add migrations.
    pub(crate) fn open_with_migrations(path: &Path, migrations: &[&str]) -> Result<Db> {
        let existed = path.exists();
        let conn = Connection::open(path)?;
        Db::prepare(conn, existed.then_some(path), migrations)
    }

    /// Applies pragmas and migrations. `existing_file` is the path of the
    /// database when it was already there before this open.
    fn prepare(
        mut conn: Connection,
        existing_file: Option<&Path>,
        migrations: &[&str],
    ) -> Result<Db> {
        // Per-connection settings that do not write to the file.
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;

        // Refuse a newer schema before anything can modify the file.
        let current = read_user_version(&conn)?;
        let known = migrations.len() as u32;
        if current > known {
            return Err(Error::validation(
                "This database was created by a newer version of Stund.",
            ));
        }

        let in_memory = conn.path().is_none_or(str::is_empty);
        if !in_memory {
            conn.pragma_update(None, "journal_mode", "WAL")?;
        }
        conn.pragma_update(None, "synchronous", "NORMAL")?;

        if let Some(path) = existing_file
            && current > 0
            && current < known
        {
            backup(&conn, path, current)?;
        }

        for (index, sql) in migrations.iter().enumerate() {
            let target = index as u32 + 1;
            if target <= current {
                continue;
            }
            // An immediate transaction takes the write lock first, so two
            // processes opening a fresh file cannot both run the migration.
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if read_user_version(&tx)? < target {
                tx.execute_batch(sql)?;
                tx.pragma_update(None, "user_version", target)?;
            }
            tx.commit()?;
        }

        Ok(Db { conn })
    }

    /// Value of `PRAGMA data_version`. Changes when another connection commits.
    pub fn data_version(&self) -> Result<i64> {
        let version = self
            .conn
            .query_row("PRAGMA data_version", [], |row| row.get(0))?;
        Ok(version)
    }

    /// Value of `PRAGMA user_version`: the number of migrations that have run.
    pub fn schema_version(&self) -> Result<u32> {
        read_user_version(&self.conn)
    }
}

fn read_user_version(conn: &Connection) -> Result<u32> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version)
}

/// Path of the backup taken before upgrading a file from `version`.
fn backup_path(path: &Path, version: u32) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".bak-v{version}"));
    PathBuf::from(name)
}

/// Writes a consistent copy of the database next to it. `VACUUM INTO` is used
/// instead of a file copy because it also includes changes that still sit in
/// the write-ahead log.
fn backup(conn: &Connection, path: &Path, version: u32) -> Result<()> {
    let target = backup_path(path, version);
    if target.exists() {
        std::fs::remove_file(&target)?;
    }
    let target = target.to_str().ok_or_else(|| {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the database path is not valid UTF-8",
        ))
    })?;
    conn.execute("VACUUM INTO ?1", [target])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(db: &Db, sql: &str) -> i64 {
        db.conn.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn override_wins_and_default_ends_with_the_file_name() {
        let overridden = db_path_for(Some(OsString::from("/somewhere/else.db"))).unwrap();
        assert_eq!(overridden, PathBuf::from("/somewhere/else.db"));

        // An empty override counts as unset.
        for unset in [None, Some(OsString::new())] {
            let path = db_path_for(unset).unwrap();
            assert!(path.ends_with(Path::new("stund").join(DB_FILE_NAME)));
        }
    }

    #[test]
    fn fresh_database_is_at_the_latest_version() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as u32);
    }

    #[test]
    fn schema_has_five_tables_and_five_indexes() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table'"
            ),
            5
        );
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' AND name LIKE 'idx_%'"
            ),
            5
        );
    }

    #[test]
    fn reopening_runs_migrations_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        drop(Db::open(&path).unwrap());
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM activities"), 2);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM settings"), 1);
        // A fresh file is not backed up.
        assert!(!backup_path(&path, 0).exists());
        assert!(!backup_path(&path, 1).exists());
    }

    #[test]
    fn files_use_wal_mode() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("test.sqlite3")).unwrap();
        let mode: String = db
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let db = Db::open_in_memory().unwrap();
        let result = db.conn.execute(
            "INSERT INTO projects (client_id, name, color, created_at)
             VALUES (999, 'Orphan', '#3B82F6', 0)",
            [],
        );
        assert!(result.is_err());
    }

    #[test]
    fn only_one_entry_can_be_running() {
        let db = Db::open_in_memory().unwrap();
        let insert_running = "INSERT INTO time_entries (start_ts, created_at, updated_at)
                              VALUES (100, 0, 0)";
        db.conn.execute(insert_running, []).unwrap();
        assert!(db.conn.execute(insert_running, []).is_err());

        db.conn
            .execute("UPDATE time_entries SET end_ts = 200", [])
            .unwrap();
        db.conn.execute(insert_running, []).unwrap();
    }

    #[test]
    fn end_before_start_is_rejected() {
        let db = Db::open_in_memory().unwrap();
        let result = db.conn.execute(
            "INSERT INTO time_entries (start_ts, end_ts, created_at, updated_at)
             VALUES (200, 100, 0, 0)",
            [],
        );
        assert!(result.is_err());
    }

    #[test]
    fn newer_database_is_refused_and_left_unmodified() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        {
            let db = Db::open(&path).unwrap();
            db.conn.pragma_update(None, "user_version", 99).unwrap();
        }
        let before = std::fs::read(&path).unwrap();

        match Db::open(&path) {
            Err(Error::Validation(message)) => {
                assert_eq!(
                    message,
                    "This database was created by a newer version of Stund."
                );
            }
            other => panic!("expected a validation error, got {other:?}"),
        }
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn existing_file_is_backed_up_before_an_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        drop(Db::open_with_migrations(&path, MIGRATIONS).unwrap());
        let latest = MIGRATIONS.len() as u32;

        let mut extended = MIGRATIONS.to_vec();
        extended.push("CREATE TABLE throw_away (id INTEGER PRIMARY KEY);");
        let db = Db::open_with_migrations(&path, &extended).unwrap();
        assert_eq!(db.schema_version().unwrap(), latest + 1);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM throw_away"), 0);

        // The backup is the database as it was before the upgrade.
        let backup = backup_path(&path, latest);
        assert_eq!(
            backup.file_name().unwrap().to_str().unwrap(),
            format!("test.sqlite3.bak-v{latest}")
        );
        let old = Db::open(&backup).unwrap();
        assert_eq!(old.schema_version().unwrap(), latest);
        assert_eq!(
            count(
                &old,
                "SELECT COUNT(*) FROM sqlite_schema WHERE name = 'throw_away'"
            ),
            0
        );
    }

    #[test]
    fn a_failing_migration_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        drop(Db::open(&path).unwrap());

        let mut broken = MIGRATIONS.to_vec();
        broken.push("CREATE TABLE half_done (id INTEGER PRIMARY KEY); THIS IS NOT SQL;");
        assert!(Db::open_with_migrations(&path, &broken).is_err());

        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM sqlite_schema WHERE name = 'half_done'"
            ),
            0
        );
    }

    #[test]
    fn a_version_1_database_is_upgraded_and_keeps_its_clients() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        {
            let old = Db::open_with_migrations(&path, &MIGRATIONS[..1]).unwrap();
            old.conn
                .execute(
                    "INSERT INTO clients (name, created_at) VALUES ('Acme AB', 0)",
                    [],
                )
                .unwrap();
        }

        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM clients WHERE name = 'Acme AB' AND tidig_id IS NULL"
            ),
            1
        );
        assert!(backup_path(&path, 1).exists());
    }

    #[test]
    fn seed_data_is_present() {
        let db = Db::open_in_memory().unwrap();
        let names: Vec<String> = db
            .conn
            .prepare("SELECT name FROM activities ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(names, ["Programmering", "Möte"]);

        let default_id = db.get_setting("default_activity_id").unwrap().unwrap();
        let default_name: String = db
            .conn
            .query_row(
                "SELECT name FROM activities WHERE id = ?1",
                [default_id.parse::<i64>().unwrap()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(default_name, "Programmering");
    }

    #[test]
    fn data_version_changes_when_another_connection_writes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        let first = Db::open(&path).unwrap();
        let second = Db::open(&path).unwrap();

        let before = first.data_version().unwrap();
        assert_eq!(first.data_version().unwrap(), before);
        second.set_setting("k", "v").unwrap();
        assert_ne!(first.data_version().unwrap(), before);
    }
}
