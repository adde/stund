//! The Stund desktop app.

// Do not open a console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    stund_app::run();
}
