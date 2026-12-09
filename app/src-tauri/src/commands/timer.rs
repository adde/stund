//! Timer commands.

use chrono::{DateTime, Utc};
use stund_core::Db;

use crate::error::CommandError;

pub fn stop_timer_impl(db: &mut Db, now: DateTime<Utc>) -> Result<(), CommandError> {
    db.stop_timer(now)?;
    Ok(())
}

#[cfg(feature = "gui")]
pub mod cmd {
    use chrono::Utc;
    use tauri::State;

    use crate::error::CommandError;
    use crate::state::AppState;

    #[tauri::command]
    pub fn stop_timer(state: State<AppState>) -> Result<(), CommandError> {
        let mut db = state.db()?;
        super::stop_timer_impl(&mut db, Utc::now())
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use stund_core::EntryMeta;

    use super::*;

    #[test]
    fn stopping_ends_the_running_entry() {
        let mut db = Db::open_in_memory().unwrap();
        let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        db.start_timer(&EntryMeta::default(), start).unwrap();

        stop_timer_impl(&mut db, start + TimeDelta::minutes(5)).unwrap();
        assert_eq!(db.running_entry().unwrap(), None);

        // Nothing running is not an error.
        stop_timer_impl(&mut db, start + TimeDelta::minutes(6)).unwrap();
    }
}
