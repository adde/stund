//! Where the database file lives. Opening it arrives with the schema.

use std::ffi::OsString;
use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::{Error, Result};

/// Environment variable that overrides the location of the database file.
pub const DB_ENV_VAR: &str = "STUND_DB";
/// File name of the database inside the data directory.
pub const DB_FILE_NAME: &str = "stund.sqlite3";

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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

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
}
