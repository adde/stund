//! The Stund desktop app: the Tauri backend.
//!
//! This crate translates requests from the frontend into calls to
//! `stund-core` and shapes the answers for display. It contains no rules.
//!
//! The window itself is behind the `gui` feature. Without it the crate is
//! only the command implementations and their data shapes, which build and
//! test on any machine.

pub mod commands;
pub mod dto;
pub mod error;

#[cfg(feature = "gui")]
pub mod state;
#[cfg(feature = "gui")]
mod watcher;

#[cfg(feature = "gui")]
pub use gui::run;

#[cfg(feature = "gui")]
mod gui {
    use stund_core::Db;
    use tauri::Manager;
    use tauri::webview::PageLoadEvent;
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

    use crate::commands;
    use crate::state::AppState;
    use crate::watcher;

    /// Opens the database and runs the app until its window is closed.
    pub fn run() {
        let context = tauri::generate_context!();
        match Db::open_default() {
            Ok(db) => run_app(db, context),
            Err(error) => report_startup_failure(&error.to_string(), context),
        }
    }

    fn run_app(db: Db, context: tauri::Context) {
        tauri::Builder::default()
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_opener::init())
            .manage(AppState::new(db))
            .invoke_handler(tauri::generate_handler![
                commands::snapshot::cmd::get_snapshot,
                commands::timer::cmd::start_timer,
                commands::timer::cmd::stop_timer,
                commands::timer::cmd::discard_timer,
                commands::timer::cmd::update_running_meta,
                commands::timer::cmd::continue_entry,
                commands::entries::cmd::entry_form_new,
                commands::entries::cmd::entry_form_edit,
                commands::entries::cmd::entry_form_recalc,
                commands::entries::cmd::entry_form_save,
                commands::entries::cmd::delete_entry,
                commands::catalog::cmd::get_catalog,
                commands::catalog::cmd::project_colors,
                commands::catalog::cmd::create_client,
                commands::catalog::cmd::rename_client,
                commands::catalog::cmd::set_client_archived,
                commands::catalog::cmd::delete_client,
                commands::catalog::cmd::create_project,
                commands::catalog::cmd::update_project,
                commands::catalog::cmd::set_project_archived,
                commands::catalog::cmd::delete_project,
                commands::catalog::cmd::create_activity,
                commands::catalog::cmd::rename_activity,
                commands::catalog::cmd::set_activity_archived,
                commands::catalog::cmd::delete_activity,
                commands::catalog::cmd::set_default_activity,
                commands::tidig::cmd::tidig_preview,
                commands::tidig::cmd::tidig_import,
                commands::export::cmd::export_presets,
                commands::export::cmd::export_preview,
                commands::export::cmd::export_default_path,
                commands::export::cmd::export_csv,
            ])
            // The window is created hidden (`visible: false`) and shown once
            // the page has loaded, so it never appears as an empty white
            // rectangle, which is most visible in dark mode.
            .on_page_load(|webview, payload| {
                if payload.event() == PageLoadEvent::Finished {
                    let _ = webview.window().show();
                }
            })
            .setup(|app| {
                watcher::start(app.handle().clone());
                Ok(())
            })
            .run(context)
            .expect("error while running Stund");
    }

    /// The database could not be opened: say why in a native dialog, then
    /// exit with code 1. No window is shown.
    fn report_startup_failure(message: &str, context: tauri::Context) {
        let message = format!("Stund could not open its database.\n\n{message}");
        eprintln!("stund: {message}");
        tauri::Builder::default()
            .plugin(tauri_plugin_dialog::init())
            .setup(move |app| {
                for window in app.webview_windows().values() {
                    let _ = window.hide();
                }
                app.dialog()
                    .message(message)
                    .title("Stund")
                    .kind(MessageDialogKind::Error)
                    .show(|_| std::process::exit(1));
                Ok(())
            })
            .run(context)
            .expect("error while running Stund");
    }
}
