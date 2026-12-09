//! Importing clients and activities from the JSON document of Tidig.

mod common;

use common::*;
use stund_core::tidig::{ProjectName, Rename, TidigCustomer, parse_catalog};
use stund_core::{Db, TidigImport};

/// A document in the shape Tidig's web interface loads, with invented names.
const DOCUMENT: &str = r##"{
    "articles": [
        { "label": "Arbete", "options": [
            { "articleId": 1, "name": "Normal", "group": "Arbete", "order": 1, "isAbsence": false, "color": "#27AE60" }
        ] }
    ],
    "customers": [
        { "label": "Senaste", "options": [
            { "customerId": 802, "name": "Nordlys Energi AB", "aliases": [], "isActive": true, "requireProject": false },
            { "customerId": 397, "name": "Åkes Bygg & Örnsköld", "aliases": ["Åkes"], "isActive": true }
        ] },
        { "label": "Övrigt", "options": [
            { "customerId": 2, "name": "Acme AB", "aliases": [], "isActive": true },
            { "customerId": 802, "name": "Nordlys Energi AB", "aliases": [], "isActive": true },
            { "customerId": 1158, "name": "Informationsverige .", "aliases": [], "isActive": true },
            { "customerId": 77, "name": "Nedlagda Bolaget", "aliases": [], "isActive": false }
        ] }
    ],
    "defaultActivities": [
        { "label": "Övrigt", "options": [
            { "name": "Analys, workshop & utredning" },
            { "name": "Möte" },
            { "name": "Programmering" },
            { "name": "Support" }
        ] }
    ],
    "employeeChildren": []
}"##;

fn customers(list: &[(i64, &str)]) -> String {
    let options = list
        .iter()
        .map(|(id, name)| {
            serde_json::json!({ "customerId": id, "name": name, "isActive": true }).to_string()
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(r#"{{ "customers": [ {{ "label": "Övrigt", "options": [{options}] }} ] }}"#)
}

fn client_names(db: &Db) -> Vec<String> {
    db.list_clients(true)
        .unwrap()
        .into_iter()
        .map(|client| client.name)
        .collect()
}

fn activity_names(db: &Db) -> Vec<String> {
    db.list_activities(true)
        .unwrap()
        .into_iter()
        .map(|activity| activity.name)
        .collect()
}

fn rename(from: &str, to: &str) -> Rename {
    Rename {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

// --- Reading the document ----------------------------------------------------

#[test]
fn the_document_is_flattened_and_a_repeated_customer_is_kept_once() {
    let catalog = parse_catalog(DOCUMENT).unwrap();
    assert_eq!(
        catalog
            .customers
            .iter()
            .map(|c| (c.id, c.name.as_str(), c.active))
            .collect::<Vec<_>>(),
        [
            (802, "Nordlys Energi AB", true),
            (397, "Åkes Bygg & Örnsköld", true),
            (2, "Acme AB", true),
            (1158, "Informationsverige .", true),
            (77, "Nedlagda Bolaget", false),
        ]
    );
    assert_eq!(
        catalog.activities,
        [
            "Analys, workshop & utredning",
            "Möte",
            "Programmering",
            "Support"
        ]
    );
}

#[test]
fn a_customer_without_the_active_flag_counts_as_active() {
    let catalog = parse_catalog(
        r#"{ "customers": [ { "options": [ { "customerId": 5, "name": " Acme AB " } ] } ] }"#,
    )
    .unwrap();
    assert_eq!(
        catalog.customers,
        [TidigCustomer {
            id: 5,
            name: "Acme AB".to_owned(),
            active: true
        }]
    );
    assert!(catalog.activities.is_empty());
}

#[test]
fn text_that_is_not_the_document_is_refused_with_a_message() {
    assert_eq!(
        validation_message(parse_catalog("{ \"customers\": [")),
        "This is not complete JSON (line 1, column 16). Copy the whole response, from the first { to the last }."
    );
    assert_eq!(
        validation_message(parse_catalog("{ \"operatingUnits\": [] }")),
        "This JSON has no \"customers\", \"defaultActivities\" or \"projects\". Copy the response that lists the customers, or the projects of a customer, in Tidig."
    );
    assert!(
        validation_message(parse_catalog(
            r#"{ "customers": [ { "options": [ { "name": "No id" } ] } ] }"#
        ))
        .starts_with("The JSON does not look like a list from Tidig: missing field `customerId`")
    );
    assert!(parse_catalog("").is_err());
}

// --- Importing ----------------------------------------------------------------

#[test]
fn a_first_import_creates_the_clients_and_the_missing_activities() {
    let mut db = db();
    let preview = db.preview_tidig_import(DOCUMENT).unwrap();
    // The preview writes nothing.
    assert!(client_names(&db).is_empty());

    let done = db.import_tidig(DOCUMENT).unwrap();
    assert_eq!(done, preview);
    assert_eq!(
        done,
        TidigImport {
            new_clients: vec![
                "Acme AB".to_owned(),
                "Informationsverige .".to_owned(),
                "Nordlys Energi AB".to_owned(),
                "Åkes Bygg & Örnsköld".to_owned(),
            ],
            new_activities: vec![
                "Analys, workshop & utredning".to_owned(),
                "Support".to_owned()
            ],
            // The two activities every database starts with.
            unchanged_activities: 2,
            skipped: vec![stund_core::tidig::Skipped {
                name: "Nedlagda Bolaget".to_owned(),
                reason: "Inactive in Tidig.".to_owned(),
            }],
            ..TidigImport::default()
        }
    );
    assert_eq!(
        client_names(&db),
        [
            "Acme AB",
            "Informationsverige .",
            "Nordlys Energi AB",
            "Åkes Bygg & Örnsköld"
        ]
    );
    assert_eq!(
        activity_names(&db),
        [
            "Analys, workshop & utredning",
            "Möte",
            "Programmering",
            "Support"
        ]
    );
    // The default activity is left alone.
    assert_eq!(
        db.default_activity().unwrap().unwrap().name,
        "Programmering"
    );
}

#[test]
fn importing_the_same_document_again_changes_nothing() {
    let mut db = db();
    db.import_tidig(DOCUMENT).unwrap();
    let again = db.import_tidig(DOCUMENT).unwrap();
    assert!(again.new_clients.is_empty() && again.renamed_clients.is_empty());
    assert!(again.new_activities.is_empty() && again.renamed_activities.is_empty());
    assert_eq!(
        (again.unchanged_clients, again.unchanged_activities),
        (4, 4)
    );
    assert_eq!(client_names(&db).len(), 4);
}

#[test]
fn a_client_typed_by_hand_is_matched_by_name_and_gets_tidigs_spelling() {
    let mut db = db();
    let typed = db.create_client("acme ab").unwrap();
    let project = db.create_project(typed.id, "Webshop", None).unwrap();

    let done = db.import_tidig(&customers(&[(2, "Acme AB")])).unwrap();
    assert_eq!(done.renamed_clients, [rename("acme ab", "Acme AB")]);
    assert!(done.new_clients.is_empty());
    // The same client, so its projects stay with it.
    assert_eq!(db.get_client(typed.id).unwrap().name, "Acme AB");
    assert_eq!(db.get_project(project.id).unwrap().client_id, typed.id);

    // A client that already has the exact name is only linked.
    let exact = db.create_client("Nordlys Energi AB").unwrap();
    let done = db
        .import_tidig(&customers(&[(2, "Acme AB"), (802, "Nordlys Energi AB")]))
        .unwrap();
    assert_eq!(done.unchanged_clients, 2);
    assert!(done.renamed_clients.is_empty() && done.new_clients.is_empty());
    assert_eq!(db.get_client(exact.id).unwrap().name, "Nordlys Energi AB");
}

#[test]
fn a_customer_renamed_in_tidig_renames_the_client() {
    let mut db = db();
    db.import_tidig(&customers(&[(2, "Acme AB"), (802, "Nordlys Energi AB")]))
        .unwrap();
    let acme = db
        .list_clients(true)
        .unwrap()
        .into_iter()
        .find(|client| client.name == "Acme AB")
        .unwrap();

    let done = db
        .import_tidig(&customers(&[
            (2, "Acme Group AB"),
            (802, "Nordlys Energi AB"),
        ]))
        .unwrap();
    assert_eq!(done.renamed_clients, [rename("Acme AB", "Acme Group AB")]);
    assert!(done.new_clients.is_empty());
    assert_eq!(db.get_client(acme.id).unwrap().name, "Acme Group AB");
    assert_eq!(client_names(&db), ["Acme Group AB", "Nordlys Energi AB"]);
}

#[test]
fn a_rename_onto_the_name_of_another_client_is_skipped() {
    let mut db = db();
    db.import_tidig(&customers(&[(2, "Acme AB")])).unwrap();
    db.create_client("Acme Group AB").unwrap();
    // The hand-made client is matched to customer 9; customer 2 cannot take its name.
    let done = db
        .import_tidig(&customers(&[(9, "Acme Group AB"), (2, "acme group ab")]))
        .unwrap();
    assert!(done.renamed_clients.is_empty());
    assert_eq!(done.skipped.len(), 1);
    assert_eq!(done.skipped[0].name, "acme group ab");
    assert_eq!(
        done.skipped[0].reason,
        "Renamed in Tidig from \"Acme AB\", but another client already has the new name."
    );
    assert_eq!(client_names(&db), ["Acme AB", "Acme Group AB"]);
}

#[test]
fn two_customers_with_the_same_name_give_one_client() {
    let mut db = db();
    let done = db
        .import_tidig(&customers(&[(1, "Acme AB"), (2, "ACME AB")]))
        .unwrap();
    assert_eq!(done.new_clients, ["Acme AB"]);
    assert_eq!(done.skipped.len(), 1);
    assert_eq!(
        done.skipped[0].reason,
        "Another customer in Tidig has the same name."
    );
    assert_eq!(client_names(&db), ["Acme AB"]);
}

#[test]
fn names_that_cannot_be_stored_are_skipped() {
    let mut db = db();
    let long = "x".repeat(101);
    let done = db
        .import_tidig(&customers(&[(1, "  "), (2, &long), (3, "Acme AB")]))
        .unwrap();
    assert_eq!(done.new_clients, ["Acme AB"]);
    assert_eq!(
        done.skipped
            .iter()
            .map(|skipped| skipped.reason.as_str())
            .collect::<Vec<_>>(),
        [
            "The name is empty.",
            "The name is longer than 100 characters."
        ]
    );
}

#[test]
fn the_spelling_of_tidig_is_kept_exactly() {
    let mut db = db();
    // Two spaces: a name typed in the app would have them collapsed.
    db.create_client("Ö. tid lön").unwrap();
    let done = db
        .import_tidig(&customers(&[(1, "Ö. tid  lön"), (2, "västra mälardalen")]))
        .unwrap();
    assert_eq!(done.renamed_clients, [rename("Ö. tid lön", "Ö. tid  lön")]);
    assert_eq!(client_names(&db), ["västra mälardalen", "Ö. tid  lön"]);
}

#[test]
fn clients_that_tidig_no_longer_lists_are_reported_and_kept() {
    let mut db = db();
    db.import_tidig(&customers(&[(2, "Acme AB"), (802, "Nordlys Energi AB")]))
        .unwrap();
    db.create_client("Egen kund").unwrap();

    let done = db.import_tidig(&customers(&[(2, "Acme AB")])).unwrap();
    // Only a client that came from Tidig can be missing from it.
    assert_eq!(done.missing_clients, ["Nordlys Energi AB"]);
    assert_eq!(
        client_names(&db),
        ["Acme AB", "Egen kund", "Nordlys Energi AB"]
    );

    // A document without customers says nothing about them.
    let only_activities = r#"{ "defaultActivities": [ { "options": [ { "name": "Test" } ] } ] }"#;
    let done = db.import_tidig(only_activities).unwrap();
    assert!(done.missing_clients.is_empty());
    assert_eq!(done.new_activities, ["Test"]);
}

#[test]
fn an_archived_client_is_matched_and_stays_archived() {
    let mut db = db();
    let client = db.create_client("Acme AB").unwrap();
    db.set_client_archived(client.id, true).unwrap();
    let done = db.import_tidig(&customers(&[(2, "Acme AB")])).unwrap();
    assert_eq!((done.new_clients.len(), done.unchanged_clients), (0, 1));
    assert!(db.get_client(client.id).unwrap().archived);
}

// --- Projects -------------------------------------------------------------------

/// The projects of one customer, as Tidig lists them.
const PROJECTS: &str = r#"{
    "projects": [
        { "label": "Senaste", "options": [
            { "projectId": 4832, "customerId": 802, "name": "Kundportal - förvaltning", "requiresDescription": false, "inactive": false },
            { "projectId": 13716, "customerId": 802, "name": "Mätvärden", "requiresDescription": false, "inactive": false }
        ] },
        { "label": "Övrigt", "options": [
            { "projectId": 4832, "customerId": 802, "name": "Kundportal - förvaltning", "requiresDescription": false, "inactive": false },
            { "projectId": 6620, "customerId": 802, "name": "NYUTVECKLING - Kundportal", "requiresDescription": false, "inactive": false },
            { "projectId": 5935, "customerId": 802, "name": "Avslutat projekt", "requiresDescription": false, "inactive": true }
        ] }
    ],
    "operatingUnits": []
}"#;

fn projects(list: &[(i64, i64, &str)]) -> String {
    let options = list
        .iter()
        .map(|(id, customer, name)| {
            serde_json::json!({ "projectId": id, "customerId": customer, "name": name, "inactive": false })
                .to_string()
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{ "projects": [ {{ "label": "Övrigt", "options": [{options}] }} ], "operatingUnits": [] }}"#
    )
}

fn project_names(db: &Db) -> Vec<String> {
    db.project_tree(true)
        .unwrap()
        .into_iter()
        .flat_map(|group| {
            let client = group.client.name;
            group
                .projects
                .into_iter()
                .map(move |project| format!("{client} / {}", project.name))
        })
        .collect()
}

fn project_name(client: &str, name: &str) -> ProjectName {
    ProjectName {
        client: client.to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn a_document_of_projects_is_read() {
    let catalog = parse_catalog(PROJECTS).unwrap();
    assert!(catalog.customers.is_empty() && catalog.activities.is_empty());
    assert_eq!(
        catalog
            .projects
            .iter()
            .map(|p| (p.id, p.customer_id, p.name.as_str(), p.active))
            .collect::<Vec<_>>(),
        [
            (4832, 802, "Kundportal - förvaltning", true),
            (13716, 802, "Mätvärden", true),
            (6620, 802, "NYUTVECKLING - Kundportal", true),
            (5935, 802, "Avslutat projekt", false),
        ]
    );
}

#[test]
fn projects_are_created_under_the_client_their_customer_became() {
    let mut db = db();
    db.import_tidig(DOCUMENT).unwrap();
    let preview = db.preview_tidig_import(PROJECTS).unwrap();
    assert!(project_names(&db).is_empty());

    let done = db.import_tidig(PROJECTS).unwrap();
    assert_eq!(done, preview);
    assert_eq!(
        done.new_projects,
        [
            project_name("Nordlys Energi AB", "Kundportal - förvaltning"),
            project_name("Nordlys Energi AB", "Mätvärden"),
            project_name("Nordlys Energi AB", "NYUTVECKLING - Kundportal"),
        ]
    );
    assert_eq!(done.skipped.len(), 1);
    assert_eq!(
        (
            done.skipped[0].name.as_str(),
            done.skipped[0].reason.as_str()
        ),
        ("Avslutat projekt", "Inactive in Tidig.")
    );
    // A document of projects says nothing about clients or activities.
    assert!(done.new_clients.is_empty() && done.missing_clients.is_empty());
    assert_eq!((done.unchanged_clients, done.unchanged_activities), (0, 0));
    assert_eq!(
        project_names(&db),
        [
            "Nordlys Energi AB / Kundportal - förvaltning",
            "Nordlys Energi AB / Mätvärden",
            "Nordlys Energi AB / NYUTVECKLING - Kundportal",
        ]
    );

    // New projects take the colours of the palette in turn.
    let colors = db
        .project_tree(true)
        .unwrap()
        .into_iter()
        .flat_map(|group| group.projects)
        .map(|project| project.color)
        .collect::<Vec<_>>();
    assert_eq!(colors, stund_core::PROJECT_COLORS[..3]);

    // Again: nothing to do.
    let again = db.import_tidig(PROJECTS).unwrap();
    assert!(again.new_projects.is_empty() && again.renamed_projects.is_empty());
    assert_eq!(again.unchanged_projects, 3);
}

#[test]
fn projects_of_an_unknown_customer_are_skipped() {
    let mut db = db();
    let done = db.import_tidig(PROJECTS).unwrap();
    assert!(done.new_projects.is_empty());
    assert_eq!(done.skipped.len(), 4);
    assert_eq!(
        done.skipped[0].reason,
        "Its customer is not in the app yet. Import the customers from Tidig first."
    );
    assert!(project_names(&db).is_empty());
}

#[test]
fn a_project_typed_by_hand_is_matched_by_name_within_its_client() {
    let mut db = db();
    db.import_tidig(&customers(&[(802, "Nordlys Energi AB"), (2, "Acme AB")]))
        .unwrap();
    let clients = db.list_clients(true).unwrap();
    let (acme, nordlys) = (&clients[0], &clients[1]);
    let typed = db.create_project(nordlys.id, "mätvärden", None).unwrap();
    // The same name under another client is another project.
    let other = db.create_project(acme.id, "Mätvärden", None).unwrap();

    let done = db
        .import_tidig(&projects(&[(13716, 802, "Mätvärden")]))
        .unwrap();
    assert_eq!(done.renamed_projects, [rename("mätvärden", "Mätvärden")]);
    assert!(done.new_projects.is_empty());
    assert_eq!(db.get_project(typed.id).unwrap().name, "Mätvärden");
    assert_eq!(db.get_project(other.id).unwrap().client_id, acme.id);
    assert_eq!(project_names(&db).len(), 2);
}

#[test]
fn a_project_renamed_in_tidig_is_renamed_and_keeps_its_entries() {
    let mut db = db();
    db.import_tidig(&customers(&[(802, "Nordlys Energi AB")]))
        .unwrap();
    db.import_tidig(&projects(&[(1, 802, "Kundportal"), (2, 802, "Mätvärden")]))
        .unwrap();
    let before = db.project_tree(true).unwrap()[0].projects[0].clone();
    assert_eq!(before.name, "Kundportal");

    let done = db
        .import_tidig(&projects(&[(1, 802, "Kundportal 2.0")]))
        .unwrap();
    assert_eq!(
        done.renamed_projects,
        [rename("Kundportal", "Kundportal 2.0")]
    );
    assert_eq!(db.get_project(before.id).unwrap().name, "Kundportal 2.0");
    // "Mätvärden" came from Tidig and is no longer listed for this customer.
    assert_eq!(
        done.missing_projects,
        [project_name("Nordlys Energi AB", "Mätvärden")]
    );
    assert_eq!(project_names(&db).len(), 2);
}

#[test]
fn project_renames_that_collide_are_skipped() {
    let mut db = db();
    db.import_tidig(&customers(&[(802, "Nordlys Energi AB"), (2, "Acme AB")]))
        .unwrap();
    db.import_tidig(&projects(&[(1, 802, "Kundportal"), (2, 802, "Mätvärden")]))
        .unwrap();

    let done = db
        .import_tidig(&projects(&[(1, 802, "Mätvärden"), (2, 802, "Mätvärden")]))
        .unwrap();
    assert!(done.renamed_projects.is_empty());
    assert_eq!(
        done.skipped[0].reason,
        "Renamed in Tidig from \"Kundportal\", but another project of this client already has the new name."
    );

    // A project that Tidig now lists under another customer is left where it is.
    let done = db.import_tidig(&projects(&[(1, 2, "Kundportal")])).unwrap();
    assert_eq!(
        done.skipped[0].reason,
        "Belongs to another customer in Tidig than in the app, where it is under Nordlys Energi AB."
    );
    assert_eq!(
        project_names(&db),
        [
            "Nordlys Energi AB / Kundportal",
            "Nordlys Energi AB / Mätvärden"
        ]
    );
}

#[test]
fn customers_and_their_projects_in_one_document_are_imported_together() {
    let mut db = db();
    let document = r#"{
        "customers": [ { "options": [ { "customerId": 802, "name": "Nordlys Energi AB", "isActive": true } ] } ],
        "projects": [ { "options": [ { "projectId": 1, "customerId": 802, "name": "Kundportal", "inactive": false } ] } ]
    }"#;
    let preview = db.preview_tidig_import(document).unwrap();
    assert_eq!(
        preview.new_projects,
        [project_name("Nordlys Energi AB", "Kundportal")]
    );
    assert_eq!(db.import_tidig(document).unwrap(), preview);
    assert_eq!(project_names(&db), ["Nordlys Energi AB / Kundportal"]);
}

#[test]
fn an_activity_gets_tidigs_spelling() {
    let mut db = db();
    let typed = db.create_activity("support").unwrap();
    let done = db
        .import_tidig(r#"{ "defaultActivities": [ { "options": [ { "name": "Support" }, { "name": "SUPPORT" }, { "name": "Möte" } ] } ] }"#)
        .unwrap();
    assert_eq!(done.renamed_activities, [rename("support", "Support")]);
    assert_eq!(done.unchanged_activities, 1);
    assert!(done.new_activities.is_empty());
    assert_eq!(db.get_activity(typed.id).unwrap().name, "Support");
}

#[test]
fn a_document_that_cannot_be_read_writes_nothing() {
    let mut db = db();
    assert!(db.import_tidig("not json").is_err());
    assert!(db.preview_tidig_import("{}").is_err());
    assert!(client_names(&db).is_empty());
    assert_eq!(activity_names(&db), ["Möte", "Programmering"]);
}

#[test]
fn the_report_serialises_with_camel_case_keys() {
    let mut db = db();
    let value = serde_json::to_value(db.import_tidig(DOCUMENT).unwrap()).unwrap();
    let mut keys = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "missingClients",
            "missingProjects",
            "newActivities",
            "newClients",
            "newProjects",
            "renamedActivities",
            "renamedClients",
            "renamedProjects",
            "skipped",
            "unchangedActivities",
            "unchangedClients",
            "unchangedProjects"
        ]
    );
    assert_eq!(value["skipped"][0]["reason"], "Inactive in Tidig.");
}
