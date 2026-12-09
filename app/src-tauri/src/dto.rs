//! Shapes sent to the frontend. Everything is ready to display: local dates
//! and clock times are strings, so the frontend has no time-zone work to do.
//! All structs serialise with camelCase keys; `lib/types.ts` in the frontend
//! mirrors them and a test per struct pins its JSON keys.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use stund_core::timeutil::local_date;
use stund_core::{
    Activity, ActivityRef, Client, ClientWithProjects, EntryDetails, Project, ProjectRef,
    SkipReason,
};

/// Everything the always-visible parts of the UI need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub today: NaiveDate,
    /// Monday of the current week.
    pub week_start: NaiveDate,
    /// First date included in `days`.
    pub history_from: NaiveDate,
    /// Non-archived clients and projects, for pickers.
    pub tree: Vec<ClientWithProjects>,
    /// Non-archived activities, for pickers.
    pub activities: Vec<Activity>,
    pub default_activity_id: Option<i64>,
    pub running: Option<EntryRow>,
    /// Newest first.
    pub days: Vec<Day>,
    /// Finished entries dated `week_start..=today`.
    pub week_finished_seconds: i64,
    /// Whether entries exist that started before `history_from`.
    pub has_older: bool,
}

/// The finished entries of one local date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date: NaiveDate,
    pub finished_seconds: i64,
    /// Finished entries only, newest first.
    pub entries: Vec<EntryRow>,
}

/// One entry, ready to display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryRow {
    pub id: i64,
    pub ticket: String,
    pub description: String,
    pub project: Option<ProjectRef>,
    pub activity: Option<ActivityRef>,
    /// Unix seconds.
    pub start: i64,
    pub end: Option<i64>,
    /// Local date of the start.
    pub date: NaiveDate,
    /// Local time of day, 24-hour: `09:00`.
    pub start_time: String,
    pub end_time: Option<String>,
    /// 0, or 1 when the end is on the next local date, and so on.
    pub end_day_offset: i64,
    /// `None` while running.
    pub seconds: Option<i64>,
}

fn clock<Tz: TimeZone>(t: DateTime<Utc>, tz: &Tz) -> String {
    t.with_timezone(tz).time().format("%H:%M").to_string()
}

impl EntryRow {
    pub fn from_details<Tz: TimeZone>(details: &EntryDetails, tz: &Tz) -> EntryRow {
        let entry = &details.entry;
        let date = local_date(entry.start, tz);
        EntryRow {
            id: entry.id,
            ticket: entry.ticket.clone(),
            description: entry.description.clone(),
            project: details.project.clone(),
            activity: details.activity.clone(),
            start: entry.start.timestamp(),
            end: entry.end.map(|end| end.timestamp()),
            date,
            start_time: clock(entry.start, tz),
            end_time: entry.end.map(|end| clock(end, tz)),
            end_day_offset: entry
                .end
                .map_or(0, |end| (local_date(end, tz) - date).num_days()),
            seconds: entry
                .end
                .map(|end| (end - entry.start).num_seconds().max(0)),
        }
    }
}

/// Everything the Projects and Activities views list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub clients: Vec<CatalogClient>,
    pub activities: Vec<CatalogActivity>,
    pub default_activity_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogClient {
    pub client: Client,
    pub projects: Vec<CatalogProject>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogProject {
    pub project: Project,
    /// Number of time entries on the project.
    pub entry_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogActivity {
    pub activity: Activity,
    /// Number of time entries with the activity.
    pub entry_count: i64,
}

/// A period of inclusive local dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DateRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

/// The periods offered by the export view, computed for today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPresets {
    pub this_week: DateRange,
    pub last_week: DateRange,
    pub this_month: DateRange,
    pub last_month: DateRange,
}

/// What an export of a period would write, and what it would leave out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPreview {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// The CSV header.
    pub header: [String; 8],
    /// Newest first.
    pub rows: Vec<PreviewRow>,
    pub skipped: Vec<SkippedRow>,
    /// Hours to report, as the export writes them: `41.5`.
    pub total_hours_text: String,
    /// Actual tracked time of the rows.
    pub total_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    pub entry_id: i64,
    /// Exactly the eight fields that are written to the file.
    pub fields: [String; 8],
    /// Actual tracked time.
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRow {
    pub entry: EntryRow,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    /// Where the file was written.
    pub path: String,
    pub row_count: usize,
    pub total_hours_text: String,
}
