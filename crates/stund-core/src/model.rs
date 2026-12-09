//! Plain data structs. Everything here serialises to JSON with camelCase keys;
//! instants are unix seconds and dates are `"YYYY-MM-DD"` strings.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A customer. Owns projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    pub id: i64,
    pub name: String,
    pub archived: bool,
}

/// Belongs to exactly one client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: i64,
    pub client_id: i64,
    pub name: String,
    /// `#RRGGBB`, upper case.
    pub color: String,
    pub archived: bool,
}

/// Kind of work, e.g. Programmering or Möte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: i64,
    pub name: String,
    pub archived: bool,
}

/// One client with its projects — the shape the project picker needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientWithProjects {
    pub client: Client,
    pub projects: Vec<Project>,
}

/// One block of time. `end` is `None` while the entry is running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeEntry {
    pub id: i64,
    pub project_id: Option<i64>,
    pub activity_id: Option<i64>,
    pub ticket: String,
    pub description: String,
    #[serde(with = "chrono::serde::ts_seconds")]
    pub start: DateTime<Utc>,
    #[serde(with = "chrono::serde::ts_seconds_option")]
    pub end: Option<DateTime<Utc>>,
}

impl TimeEntry {
    pub fn is_running(&self) -> bool {
        self.end.is_none()
    }

    /// `end − start`, or `now − start` while running. Never negative.
    pub fn duration_seconds(&self, now: DateTime<Utc>) -> i64 {
        (self.end.unwrap_or(now) - self.start).num_seconds().max(0)
    }

    /// The classification fields of the entry.
    pub fn meta(&self) -> EntryMeta {
        EntryMeta {
            project_id: self.project_id,
            activity_id: self.activity_id,
            ticket: self.ticket.clone(),
            description: self.description.clone(),
        }
    }
}

/// The user-editable classification of an entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryMeta {
    pub project_id: Option<i64>,
    pub activity_id: Option<i64>,
    pub ticket: String,
    pub description: String,
}

/// The project of an entry, with its client, as needed for display and export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRef {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub client_id: i64,
    pub client_name: String,
}

/// The activity of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRef {
    pub id: i64,
    pub name: String,
}

/// An entry joined with the names needed to display or export it.
/// Archived projects, clients and activities are included like any other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryDetails {
    pub entry: TimeEntry,
    pub project: Option<ProjectRef>,
    pub activity: Option<ActivityRef>,
}
