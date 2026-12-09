//! All rules of the Stund time tracker.
//!
//! The crate never reads the clock or the machine's time zone: functions that
//! need "now" take it as an argument, and functions that need local dates take
//! a `chrono::TimeZone`. The GUI and the CLI pass the real values; tests pass
//! fixed ones.

pub mod db;
pub mod error;

pub use db::default_db_path;
pub use error::{Error, Result};
