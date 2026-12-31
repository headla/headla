//! Every table of Headla is known by name (issue #1378): what it holds is a system collection with a route of its own, or it is internal and
//! its name is one no collection of a project can take. The closest test, `every_collection_the_server_logs_is_in_the_admins_list` in
//! `activity_names.rs`, reads the names the activity log gets and not the tables, so it cannot be extended to them.

use headla_arch::source_scan::root;
use headla_core::model::system::{is_reserved, is_system};
use std::collections::BTreeSet;
use std::fs;

/// The tables that hold what Headla needs for its own work and that no route shows as a list of its own (without `headla_`). A project may
/// have a collection of such a name (`devices`): its table is another one, and no address or line of the activity log means both.
const INTERNAL: [&str; 21] = [
    "aliases",
    "auth_flows",
    "auth_providers",
    "devices",
    "drafts",
    "export_offsets",
    "identities",
    "one_time_tokens",
    "outbox",
    "processed_messages",
    "recovery_codes",
    "revisions",
    "role_policies",
    "schedules",
    "security_events",
    "spent_tokens",
    "user_preferences",
    "user_roles",
    "webhook_deliveries",
    "apalis.jobs",
    "apalis.workers",
];

/// The tables that the text of a migration makes.
fn tables(sql: &str) -> BTreeSet<String> {
    sql.lines()
        .filter_map(|l| l.trim_start().strip_prefix("CREATE TABLE "))
        .map(|rest| rest.trim_start_matches("IF NOT EXISTS "))
        .filter_map(|rest| rest.split([' ', '(']).next())
        .map(str::to_string)
        .collect()
}

/// What is wrong with the table `name`, if anything.
fn fault(name: &str) -> Option<String> {
    let bare = name.strip_prefix("headla_").unwrap_or(name);
    if INTERNAL.contains(&bare) {
        // A table of another schema (the queue's) is never in the way of a collection.
        return (!is_reserved(name) && !name.contains('.'))
            .then(|| format!("{name}: a project can make a collection of this name"));
    }
    (!is_system(bare)).then(|| {
        format!("{name}: name it in SYSTEM_COLLECTIONS (crates/core/src/model/system.rs) with its route, or in INTERNAL here")
    })
}

#[test]
fn every_table_of_headla_is_a_system_collection_or_a_reserved_name() {
    let mut all = BTreeSet::new();
    for file in fs::read_dir(root().join("migrations")).unwrap().flatten() {
        all.extend(tables(&fs::read_to_string(file.path()).unwrap()));
    }
    assert!(all.len() >= 30, "{all:?}");
    let faults: Vec<String> = all.iter().filter_map(|t| fault(t)).collect();
    assert!(faults.is_empty(), "{faults:#?}");
    // The list of internal tables holds no table that is gone.
    for name in INTERNAL {
        assert!(
            all.contains(name) || all.contains(&format!("headla_{name}")),
            "{name} is no table"
        );
    }
}

#[test]
fn a_planted_table_that_nobody_named_is_found() {
    let sql =
        "CREATE TABLE headla_parcels (\n  id int\n);\n  CREATE TABLE IF NOT EXISTS notes(x int);\n";
    let found = tables(sql);
    let names: Vec<&str> = found.iter().map(String::as_str).collect();
    assert_eq!(names, ["headla_parcels", "notes"]);
    assert!(names.iter().all(|t| fault(t).is_some()));
    assert!(
        fault("devices").is_some(),
        "an internal table without the prefix"
    );
    assert_eq!(fault("headla_devices"), None);
    assert_eq!(fault("headla_users"), None);
}
