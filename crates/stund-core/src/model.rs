//! Plain data structs. Everything here serialises to JSON with camelCase keys;
//! instants are unix seconds and dates are `"YYYY-MM-DD"` strings.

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
