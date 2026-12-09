//! State shared by all commands.

use std::sync::{Mutex, MutexGuard};

use stund_core::Db;

use crate::error::CommandError;

pub struct AppState {
    pub db: Mutex<Db>,
}

impl AppState {
    pub fn new(db: Db) -> AppState {
        AppState { db: Mutex::new(db) }
    }

    /// Locks the database for the duration of one command.
    pub fn db(&self) -> Result<MutexGuard<'_, Db>, CommandError> {
        self.db.lock().map_err(CommandError::internal)
    }
}
