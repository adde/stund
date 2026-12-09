//! Commands behind "Import from Tidig". Reading the pasted document and
//! deciding what to create or rename is the core's.

use stund_core::{Db, TidigImport};

use crate::error::CommandError;

/// What importing the pasted document would do. Writes nothing.
pub fn tidig_preview_impl(db: &Db, text: &str) -> Result<TidigImport, CommandError> {
    Ok(db.preview_tidig_import(text)?)
}

/// Imports the pasted document and reports what was done.
pub fn tidig_import_impl(db: &mut Db, text: &str) -> Result<TidigImport, CommandError> {
    Ok(db.import_tidig(text)?)
}

#[cfg(feature = "gui")]
pub mod cmd {
    use stund_core::TidigImport;
    use tauri::State;

    use crate::error::CommandError;
    use crate::state::AppState;

    #[tauri::command]
    pub fn tidig_preview(
        state: State<AppState>,
        text: String,
    ) -> Result<TidigImport, CommandError> {
        super::tidig_preview_impl(&*state.db()?, &text)
    }

    #[tauri::command]
    pub fn tidig_import(state: State<AppState>, text: String) -> Result<TidigImport, CommandError> {
        super::tidig_import_impl(&mut *state.db()?, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;

    const DOCUMENT: &str = r#"{
        "customers": [ { "label": "Övrigt", "options": [
            { "customerId": 2, "name": "Acme AB", "isActive": true }
        ] } ],
        "defaultActivities": [ { "label": "Övrigt", "options": [ { "name": "Support" } ] } ]
    }"#;

    #[test]
    fn the_preview_writes_nothing_and_the_import_does_what_it_showed() {
        let mut db = Db::open_in_memory().unwrap();
        let preview = tidig_preview_impl(&db, DOCUMENT).unwrap();
        assert!(db.list_clients(true).unwrap().is_empty());

        let done = tidig_import_impl(&mut db, DOCUMENT).unwrap();
        assert_eq!(done, preview);
        assert_eq!(done.new_clients, ["Acme AB"]);
        assert_eq!(done.new_activities, ["Support"]);
        assert_eq!(db.list_clients(true).unwrap().len(), 1);
    }

    #[test]
    fn text_that_cannot_be_read_is_a_validation_error() {
        let mut db = Db::open_in_memory().unwrap();
        let error = tidig_import_impl(&mut db, "{}").unwrap_err();
        assert_eq!(error.kind, ErrorKind::Validation);
        assert!(error.message.starts_with("This JSON has no \"customers\""));
    }
}
