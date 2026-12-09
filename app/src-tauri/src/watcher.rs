//! Tells the frontend when to reload: when another process (the CLI, a second
//! window) has written to the database, and when the local date changes.

use std::thread;
use std::time::Duration;

use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// Another connection committed a change.
pub const DATA_CHANGED: &str = "data-changed";
/// Local midnight passed.
pub const DAY_CHANGED: &str = "day-changed";

const INTERVAL: Duration = Duration::from_secs(1);

/// SQLite's `data_version` only changes for commits made by *other*
/// connections, so the app's own writes do not trigger a reload.
fn data_version(app: &AppHandle) -> Option<i64> {
    let state = app.state::<AppState>();
    let db = state.db.lock().ok()?;
    db.data_version().ok()
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut last_version = data_version(&app);
        let mut last_date = Local::now().date_naive();
        loop {
            thread::sleep(INTERVAL);

            let version = data_version(&app);
            if version.is_some() && version != last_version {
                last_version = version;
                // A failed emit means the window is gone; nothing to do.
                let _ = app.emit(DATA_CHANGED, ());
            }

            let date = Local::now().date_naive();
            if date != last_date {
                last_date = date;
                let _ = app.emit(DAY_CHANGED, ());
            }
        }
    });
}
