//! All rules of the Stund time tracker.
//!
//! The crate never reads the clock or the machine's time zone: functions that
//! need "now" take it as an argument, and functions that need local dates take
//! a `chrono::TimeZone`. The GUI and the CLI pass the real values; tests pass
//! fixed ones.

pub mod catalog;
pub mod db;
pub mod entries;
pub mod entry_form;
pub mod error;
pub mod export;
pub mod model;
pub mod settings;
pub mod tidig;
pub mod timer;
pub mod timeutil;

pub use catalog::{PROJECT_COLORS, ProjectChange, normalize_name};
pub use db::{Db, default_db_path};
pub use entries::{DayGroup, group_by_day, total_seconds};
pub use entry_form::{EntryForm, FormCheck, LastEdited, TimeField};
pub use error::{Error, Result};
pub use export::{ExportPreset, ExportReport, ExportRow, SkipReason, SkippedEntry};
pub use model::{
    Activity, ActivityRef, Client, ClientWithProjects, EntryDetails, EntryMeta, Project,
    ProjectRef, TimeEntry,
};
pub use tidig::TidigImport;
