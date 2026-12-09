//! Importing clients, projects and activities from Tidig.
//!
//! Tidig has no public API, but its web interface loads its lists as JSON
//! documents: one with all customers and activities, and one per customer
//! with that customer's projects. The user copies a document and pastes it
//! into the app; this module reads it and brings the catalog in line.
//!
//! The import only adds and renames. It never deletes or archives anything,
//! so pasting an incomplete document cannot lose data.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::catalog::{MAX_NAME_CHARS, PROJECT_COLORS};
use crate::db::{Db, SQL_NOW};
use crate::error::{Error, Result};

/// One customer as Tidig lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TidigCustomer {
    /// Tidig's own id. It stays the same when the customer is renamed.
    pub id: i64,
    pub name: String,
    pub active: bool,
}

/// One project as Tidig lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TidigProject {
    pub id: i64,
    /// The Tidig id of the customer it belongs to.
    pub customer_id: i64,
    pub name: String,
    pub active: bool,
}

/// The parts of a document from Tidig that the import uses. A document has
/// either customers and activities, or the projects of one customer; the
/// import handles whatever is there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TidigCatalog {
    pub customers: Vec<TidigCustomer>,
    pub activities: Vec<String>,
    pub projects: Vec<TidigProject>,
}

/// A name that changes: `from` is what the app has, `to` what Tidig has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rename {
    pub from: String,
    pub to: String,
}

/// A project together with the name of its client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectName {
    pub client: String,
    pub name: String,
}

/// Something in the document that the import leaves out, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub name: String,
    pub reason: String,
}

/// What an import does. The preview and the import itself both return it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TidigImport {
    /// Sorted by name.
    pub new_clients: Vec<String>,
    pub renamed_clients: Vec<Rename>,
    /// Clients that already have Tidig's name.
    pub unchanged_clients: usize,
    /// In the order of the document.
    pub new_projects: Vec<ProjectName>,
    pub renamed_projects: Vec<Rename>,
    pub unchanged_projects: usize,
    /// Sorted by name.
    pub new_activities: Vec<String>,
    pub renamed_activities: Vec<Rename>,
    pub unchanged_activities: usize,
    pub skipped: Vec<Skipped>,
    /// Clients that came from Tidig earlier and are not in this document.
    /// They are only reported.
    pub missing_clients: Vec<String>,
    /// Projects that came from Tidig earlier and are not among the projects
    /// the document lists for their customer. They are only reported.
    pub missing_projects: Vec<ProjectName>,
}

// --- Reading the document ---------------------------------------------------

/// Tidig groups its lists for display: `[{ "label": …, "options": […] }]`.
#[derive(Deserialize)]
struct Group<T> {
    options: Option<Vec<T>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCustomer {
    customer_id: i64,
    name: String,
    is_active: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawProject {
    project_id: i64,
    customer_id: i64,
    name: String,
    inactive: Option<bool>,
}

#[derive(Deserialize)]
struct RawActivity {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCatalog {
    customers: Option<Vec<Group<RawCustomer>>>,
    default_activities: Option<Vec<Group<RawActivity>>>,
    projects: Option<Vec<Group<RawProject>>>,
}

/// The lists of a document that the import reads.
const KEYS: [&str; 3] = ["customers", "defaultActivities", "projects"];

fn flatten<T>(groups: Option<Vec<Group<T>>>) -> impl Iterator<Item = T> {
    groups
        .into_iter()
        .flatten()
        .flat_map(|group| group.options.into_iter().flatten())
}

/// How names are compared: without regard to case or to the amount of
/// whitespace. `to_lowercase` handles å, ä and ö.
fn key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Reads a document copied from Tidig. Only `customers`, `defaultActivities`
/// and `projects` are used; everything else in it is ignored. Tidig repeats
/// its most recent customers and projects in a group of their own; each one
/// is kept once.
pub fn parse_catalog(text: &str) -> Result<TidigCatalog> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).map_err(|error| {
        Error::validation(format!(
            "This is not complete JSON (line {}, column {}). Copy the whole response, from the first {{ to the last }}.",
            error.line(),
            error.column()
        ))
    })?;
    if !KEYS.iter().any(|key| value.get(key).is_some()) {
        return Err(Error::validation(
            "This JSON has no \"customers\", \"defaultActivities\" or \"projects\". Copy the response that lists the customers, or the projects of a customer, in Tidig.",
        ));
    }
    let raw: RawCatalog = serde_json::from_value(value).map_err(|error| {
        Error::validation(format!(
            "The JSON does not look like a list from Tidig: {error}."
        ))
    })?;

    let mut catalog = TidigCatalog::default();
    let mut seen = HashSet::new();
    for customer in flatten(raw.customers) {
        if seen.insert(customer.customer_id) {
            catalog.customers.push(TidigCustomer {
                id: customer.customer_id,
                name: customer.name.trim().to_owned(),
                active: customer.is_active.unwrap_or(true),
            });
        }
    }
    let mut seen = HashSet::new();
    for project in flatten(raw.projects) {
        if seen.insert(project.project_id) {
            catalog.projects.push(TidigProject {
                id: project.project_id,
                customer_id: project.customer_id,
                name: project.name.trim().to_owned(),
                active: !project.inactive.unwrap_or(false),
            });
        }
    }
    let mut seen = HashSet::new();
    for activity in flatten(raw.default_activities) {
        let name = activity.name.trim().to_owned();
        if seen.insert(key(&name)) {
            catalog.activities.push(name);
        }
    }
    Ok(catalog)
}

// --- Working out what to do -------------------------------------------------

/// Why a name from Tidig cannot be stored, if it cannot.
fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        Some("The name is empty.".to_owned())
    } else if name.chars().count() > MAX_NAME_CHARS {
        Some(format!(
            "The name is longer than {MAX_NAME_CHARS} characters."
        ))
    } else {
        None
    }
}

/// A client while the plan is made: one in the database, or one the plan
/// is about to create (`id` is `None`).
struct KnownClient {
    id: Option<i64>,
    name: String,
    tidig_id: Option<i64>,
}

/// A project while the plan is made. `client` is an index into the clients.
struct KnownProject {
    id: Option<i64>,
    client: usize,
    name: String,
    tidig_id: Option<i64>,
}

enum ClientStep {
    Create {
        tidig_id: i64,
        name: String,
    },
    /// Remember the Tidig id and take over Tidig's spelling of the name.
    Link {
        id: i64,
        tidig_id: i64,
        name: String,
    },
}

enum ProjectStep {
    /// The client is named by its Tidig id, because the plan may be about to
    /// create it.
    Create {
        customer_id: i64,
        tidig_id: i64,
        name: String,
    },
    Link {
        id: i64,
        tidig_id: i64,
        name: String,
    },
}

enum ActivityStep {
    Create { name: String },
    Rename { id: i64, name: String },
}

struct Plan {
    report: TidigImport,
    clients: Vec<ClientStep>,
    projects: Vec<ProjectStep>,
    activities: Vec<ActivityStep>,
}

fn sort_names(names: &mut [String]) {
    names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
}

fn skip(report: &mut TidigImport, name: &str, reason: impl Into<String>) {
    report.skipped.push(Skipped {
        name: name.to_owned(),
        reason: reason.into(),
    });
}

/// Compares the document with the database.
///
/// A customer is matched to a client by its Tidig id if the client has one,
/// otherwise by name; a project likewise, by name among the projects of its
/// client. A match takes over Tidig's spelling; anything without a match is
/// new. Activities have no id in Tidig and are matched by name.
fn plan(conn: &Connection, catalog: &TidigCatalog) -> Result<Plan> {
    let mut report = TidigImport::default();
    let mut clients = load_clients(conn)?;
    let client_steps = plan_clients(&mut report, &mut clients, &catalog.customers);
    let project_steps = plan_projects(conn, &mut report, &clients, &catalog.projects)?;
    let activity_steps = plan_activities(conn, &mut report, &catalog.activities)?;
    Ok(Plan {
        report,
        clients: client_steps,
        projects: project_steps,
        activities: activity_steps,
    })
}

fn load_clients(conn: &Connection) -> Result<Vec<KnownClient>> {
    let clients = conn
        .prepare("SELECT id, name, tidig_id FROM clients")?
        .query_map([], |row| {
            Ok(KnownClient {
                id: Some(row.get(0)?),
                name: row.get(1)?,
                tidig_id: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(clients)
}

fn plan_clients(
    report: &mut TidigImport,
    known: &mut Vec<KnownClient>,
    customers: &[TidigCustomer],
) -> Vec<ClientStep> {
    if !customers.is_empty() {
        let listed: HashSet<i64> = customers.iter().map(|customer| customer.id).collect();
        report.missing_clients = known
            .iter()
            .filter(|client| client.tidig_id.is_some_and(|id| !listed.contains(&id)))
            .map(|client| client.name.clone())
            .collect();
        sort_names(&mut report.missing_clients);
    }

    let mut steps = Vec::new();
    for customer in customers {
        let name = &customer.name;
        if let Some(problem) = name_problem(name) {
            skip(report, name, problem);
            continue;
        }

        let by_id = known
            .iter()
            .position(|client| client.tidig_id == Some(customer.id));
        let by_name = || {
            known
                .iter()
                .position(|client| key(&client.name) == key(name))
        };
        let Some(index) = by_id.or_else(by_name) else {
            if customer.active {
                report.new_clients.push(name.clone());
                steps.push(ClientStep::Create {
                    tidig_id: customer.id,
                    name: name.clone(),
                });
                known.push(KnownClient {
                    id: None,
                    name: name.clone(),
                    tidig_id: Some(customer.id),
                });
            } else {
                skip(report, name, "Inactive in Tidig.");
            }
            continue;
        };

        // Matched by name to a client that belongs to another customer.
        if known[index].tidig_id.is_some_and(|id| id != customer.id) {
            skip(report, name, "Another customer in Tidig has the same name.");
            continue;
        }
        // Renamed in Tidig to a name that another client already has.
        let taken = known
            .iter()
            .enumerate()
            .any(|(other, client)| other != index && key(&client.name) == key(name));
        if taken {
            let reason = format!(
                "Renamed in Tidig from \"{}\", but another client already has the new name.",
                known[index].name
            );
            skip(report, name, reason);
            continue;
        }

        let client = &mut known[index];
        let Some(id) = client.id else { continue };
        let linked = client.tidig_id == Some(customer.id);
        if client.name == *name {
            report.unchanged_clients += 1;
            if linked {
                continue;
            }
        } else {
            report.renamed_clients.push(Rename {
                from: client.name.clone(),
                to: name.clone(),
            });
        }
        steps.push(ClientStep::Link {
            id,
            tidig_id: customer.id,
            name: name.clone(),
        });
        client.name = name.clone();
        client.tidig_id = Some(customer.id);
    }
    sort_names(&mut report.new_clients);
    steps
}

fn plan_projects(
    conn: &Connection,
    report: &mut TidigImport,
    clients: &[KnownClient],
    projects: &[TidigProject],
) -> Result<Vec<ProjectStep>> {
    let mut steps = Vec::new();
    if projects.is_empty() {
        return Ok(steps);
    }

    let mut known = Vec::new();
    {
        let mut statement = conn.prepare("SELECT id, client_id, name, tidig_id FROM projects")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let client_id: i64 = row.get(1)?;
            // Every project has a client; the foreign key guarantees it.
            if let Some(client) = clients.iter().position(|c| c.id == Some(client_id)) {
                known.push(KnownProject {
                    id: Some(row.get(0)?),
                    client,
                    name: row.get(2)?,
                    tidig_id: row.get(3)?,
                });
            }
        }
    }

    // The document lists all projects of the customers it mentions, so one
    // that came from Tidig earlier and is absent now has left Tidig.
    let customers: HashSet<i64> = projects.iter().map(|project| project.customer_id).collect();
    let listed: HashSet<i64> = projects.iter().map(|project| project.id).collect();
    report.missing_projects = known
        .iter()
        .filter(|project| {
            clients[project.client]
                .tidig_id
                .is_some_and(|id| customers.contains(&id))
                && project.tidig_id.is_some_and(|id| !listed.contains(&id))
        })
        .map(|project| ProjectName {
            client: clients[project.client].name.clone(),
            name: project.name.clone(),
        })
        .collect();

    for project in projects {
        let name = &project.name;
        if let Some(problem) = name_problem(name) {
            skip(report, name, problem);
            continue;
        }
        let Some(client) = clients
            .iter()
            .position(|client| client.tidig_id == Some(project.customer_id))
        else {
            skip(
                report,
                name,
                "Its customer is not in the app yet. Import the customers from Tidig first.",
            );
            continue;
        };

        let by_id = known
            .iter()
            .position(|other| other.tidig_id == Some(project.id));
        let by_name = || {
            known
                .iter()
                .position(|other| other.client == client && key(&other.name) == key(name))
        };
        let Some(index) = by_id.or_else(by_name) else {
            if project.active {
                report.new_projects.push(ProjectName {
                    client: clients[client].name.clone(),
                    name: name.clone(),
                });
                steps.push(ProjectStep::Create {
                    customer_id: project.customer_id,
                    tidig_id: project.id,
                    name: name.clone(),
                });
                known.push(KnownProject {
                    id: None,
                    client,
                    name: name.clone(),
                    tidig_id: Some(project.id),
                });
            } else {
                skip(report, name, "Inactive in Tidig.");
            }
            continue;
        };

        if known[index].client != client {
            let reason = format!(
                "Belongs to another customer in Tidig than in the app, where it is under {}.",
                clients[known[index].client].name
            );
            skip(report, name, reason);
            continue;
        }
        if known[index].tidig_id.is_some_and(|id| id != project.id) {
            skip(
                report,
                name,
                "Another project of this customer in Tidig has the same name.",
            );
            continue;
        }
        let taken = known.iter().enumerate().any(|(other, existing)| {
            other != index && existing.client == client && key(&existing.name) == key(name)
        });
        if taken {
            let reason = format!(
                "Renamed in Tidig from \"{}\", but another project of this client already has the new name.",
                known[index].name
            );
            skip(report, name, reason);
            continue;
        }

        let existing = &mut known[index];
        let Some(id) = existing.id else { continue };
        let linked = existing.tidig_id == Some(project.id);
        if existing.name == *name {
            report.unchanged_projects += 1;
            if linked {
                continue;
            }
        } else {
            report.renamed_projects.push(Rename {
                from: existing.name.clone(),
                to: name.clone(),
            });
        }
        steps.push(ProjectStep::Link {
            id,
            tidig_id: project.id,
            name: name.clone(),
        });
        existing.name = name.clone();
        existing.tidig_id = Some(project.id);
    }
    Ok(steps)
}

fn plan_activities(
    conn: &Connection,
    report: &mut TidigImport,
    names: &[String],
) -> Result<Vec<ActivityStep>> {
    let mut steps = Vec::new();
    if names.is_empty() {
        return Ok(steps);
    }
    let mut known = conn
        .prepare("SELECT id, name FROM activities")?
        .query_map([], |row| {
            Ok((Some(row.get::<_, i64>(0)?), row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    for name in names {
        if let Some(problem) = name_problem(name) {
            skip(report, name, problem);
            continue;
        }
        match known
            .iter_mut()
            .find(|(_, existing)| key(existing) == key(name))
        {
            Some((_, existing)) if existing == name => report.unchanged_activities += 1,
            Some((Some(id), existing)) => {
                report.renamed_activities.push(Rename {
                    from: existing.clone(),
                    to: name.clone(),
                });
                steps.push(ActivityStep::Rename {
                    id: *id,
                    name: name.clone(),
                });
                *existing = name.clone();
            }
            // Created earlier in this plan. The document was deduplicated, so
            // this does not happen.
            Some((None, _)) => {}
            None => {
                report.new_activities.push(name.clone());
                steps.push(ActivityStep::Create { name: name.clone() });
                known.push((None, name.clone()));
            }
        }
    }
    sort_names(&mut report.new_activities);
    Ok(steps)
}

impl Db {
    /// What importing the pasted document would do. Writes nothing.
    pub fn preview_tidig_import(&self, text: &str) -> Result<TidigImport> {
        Ok(plan(&self.conn, &parse_catalog(text)?)?.report)
    }

    /// Imports the pasted document and reports what was done. One
    /// transaction: either everything is written or nothing.
    pub fn import_tidig(&mut self, text: &str) -> Result<TidigImport> {
        let catalog = parse_catalog(text)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let plan = plan(&tx, &catalog)?;

        for step in &plan.clients {
            match step {
                ClientStep::Create { tidig_id, name } => tx.execute(
                    &format!(
                        "INSERT INTO clients (name, tidig_id, created_at) VALUES (?1, ?2, {SQL_NOW})"
                    ),
                    params![name, tidig_id],
                )?,
                ClientStep::Link { id, tidig_id, name } => tx.execute(
                    "UPDATE clients SET name = ?1, tidig_id = ?2 WHERE id = ?3",
                    params![name, tidig_id, id],
                )?,
            };
        }

        // New projects take the next colours of the palette, like projects
        // added by hand.
        let mut project_count: i64 =
            tx.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;
        for step in &plan.projects {
            match step {
                ProjectStep::Create {
                    customer_id,
                    tidig_id,
                    name,
                } => {
                    let client_id: i64 = tx
                        .query_row(
                            "SELECT id FROM clients WHERE tidig_id = ?1",
                            [customer_id],
                            |row| row.get(0),
                        )
                        .optional()?
                        .ok_or(Error::NotFound {
                            entity: "client",
                            id: *customer_id,
                        })?;
                    let color = PROJECT_COLORS[project_count as usize % PROJECT_COLORS.len()];
                    tx.execute(
                        &format!(
                            "INSERT INTO projects (client_id, name, color, tidig_id, created_at)
                             VALUES (?1, ?2, ?3, ?4, {SQL_NOW})"
                        ),
                        params![client_id, name, color, tidig_id],
                    )?;
                    project_count += 1;
                }
                ProjectStep::Link { id, tidig_id, name } => {
                    tx.execute(
                        "UPDATE projects SET name = ?1, tidig_id = ?2 WHERE id = ?3",
                        params![name, tidig_id, id],
                    )?;
                }
            }
        }

        for step in &plan.activities {
            match step {
                ActivityStep::Create { name } => tx.execute(
                    &format!("INSERT INTO activities (name, created_at) VALUES (?1, {SQL_NOW})"),
                    [name],
                )?,
                ActivityStep::Rename { id, name } => tx.execute(
                    "UPDATE activities SET name = ?1 WHERE id = ?2",
                    params![name, id],
                )?,
            };
        }
        tx.commit()?;
        Ok(plan.report)
    }
}
