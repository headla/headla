//! Every collection name the server logs as fixed text is in the admin's list of system collections (issue #1241), over the real tree and on
//! planted text. Closest existing test: `crates/core/tests/audit_actions.rs`, which reads the action of the same calls; it compares with a
//! list of the core crate and reads no constants, while this list is in the source of the admin, which only the rules of this crate read.

use headla_arch::activity_names::{listed, logged, unlisted, LIST};
use headla_arch::source_scan::rust_sources;
use headla_core::model::system::is_system;
use std::collections::BTreeSet;

const SERVICE: &str = "crates/services/src/a.rs";

/// The list of the admin with `users` and `row_policies`, the second written over lines as `cargo fmt` does.
const ADMIN: &str = "/// \"no\"\npub const SYSTEM: [(&str, &str); 2] = [\n    (\"users\", key!(\"common-users\")),\n    (\n        \"row_policies\",\n        key!(\"common-row-policies\"),\n    ),\n];\nconst OTHER: &str = \"planted\";\n";

fn tree(service: &str) -> Vec<(String, String)> {
    vec![
        (LIST.to_string(), ADMIN.to_string()),
        (SERVICE.to_string(), service.to_string()),
    ]
}

#[test]
fn every_collection_the_server_logs_is_in_the_admins_list() {
    let sources = rust_sources();
    assert_eq!(unlisted(&sources), Vec::<String>::new());
    // The calls of today are read, so the rule does not pass by reading nothing.
    let names: BTreeSet<String> = logged(&sources)
        .into_iter()
        .filter_map(|l| l.name.ok())
        .collect();
    for name in [
        "access_policies",
        "indexes",
        "jobs",
        "project",
        "relations",
        "users",
        "webhooks",
    ] {
        assert!(names.contains(name), "{name} is not read: {names:?}");
    }
}

#[test]
fn a_planted_name_that_is_not_in_the_list_is_found() {
    let service = r#"
const LOGGED: &str = "constant";
fn f() {
    let a = Audit::new(acc, "create", "planted", id);
    let b = Audit::new(&actor(Some(&u.id), from), "create", "users", (1, 2));
    let c = Audit::new(
        acc,
        "crea,te(",
        "over_lines",
        &user.id,
    );
    let d = Audit::new(acc, "create", LOGGED, id);
    let e = Audit::new_item([acc, b][0], "create", "item");
    let f = self.audit_of(acc, ("update", "tuple", id), names::USER_UPDATED);
    let g = Audit::new(acc, "create", coll, id);
    let h = Audit::new(acc, "create", crate::a::ELSEWHERE, id);
    // Audit::new(acc, "create", "comment", id);
    let i = Audit::new(acc, "update", "row_policies", id);
    let j = Audit::new_item(acc, "create", &c.collection);
    let k = self.audit_of(acc, ("update", coll, id), names::USER_UPDATED);
    let l = self.audit_of(acc, what, names::USER_UPDATED);
}
#[cfg(test)]
mod tests {
    fn t() { Audit::new(acc, "create", "in_a_test", id); }
}
"#;
    let missing = |line: usize, name: &str| {
        format!("{SERVICE}:{line}: \"{name}\" is not in SYSTEM of {LIST}")
    };
    let unread = |line: usize, argument: &str| {
        format!("{SERVICE}:{line}: `{argument}` is not fixed text: write the name, or a constant of this file")
    };
    assert_eq!(
        unlisted(&tree(service)),
        [
            missing(4, "planted"),
            missing(6, "over_lines"),
            missing(12, "constant"),
            missing(13, "item"),
            missing(14, "tuple"),
            unread(15, "coll"),
            format!("{SERVICE}:16: `crate::a::ELSEWHERE` is not a constant of this file"),
            unread(19, "&c.collection"),
            unread(20, "coll"),
            unread(21, "what"),
        ]
    );
}

// Closest test: the one above; it plants its calls in one file, and which names may be variables depends on the file.
#[test]
fn a_name_in_a_variable_is_a_collection_of_the_project_in_the_item_services_only() {
    let call = "fn f() { Audit::new(acc, \"create\", coll, id); Audit::new(acc, \"create\", \"planted\", id); }";
    let faults = |path: &str| {
        let sources = [
            (LIST.to_string(), ADMIN.to_string()),
            (path.to_string(), call.to_string()),
        ];
        unlisted(&sources).len()
    };
    // The items, and the two helpers that pass on the name their caller gives: the call of the helper is read.
    for path in [
        "crates/services/src/items/write/a.rs",
        "crates/services/src/shared/crud.rs",
        "crates/core/src/activity/audit.rs",
    ] {
        assert_eq!(faults(path), 1, "only the planted name in {path}");
    }
    for path in [
        "crates/services/src/model/rename.rs",
        "crates/services/src/shared/other.rs",
        "crates/db/src/repositories/items/a.rs",
    ] {
        assert_eq!(faults(path), 2, "{path}");
    }
}

// Closest test: `every_collection_the_server_logs_is_in_the_admins_list`, which holds the server to the list; this one holds the list to
// the names a person cannot take, or an entry about an item of theirs would read as one of Headla's own (issue #1315).
#[test]
fn no_collection_of_a_project_can_have_the_name_of_a_system_collection() {
    let sources = rust_sources();
    let list = sources.iter().find(|(path, _)| path == LIST);
    let names = list.map(|(_, text)| listed(text)).unwrap_or_default();
    assert!(names.contains("webhooks"), "the list is read: {names:?}");
    let free: Vec<&String> = names.iter().filter(|name| !is_system(name)).collect();
    assert!(free.is_empty(), "not in SYSTEM_COLLECTIONS: {free:?}");
}

// Closest test: the first planted one; it plants calls, this one plants the list and the files that are not the server's.
#[test]
fn the_list_is_read_by_its_names_only_and_a_list_that_is_gone_holds_nothing() {
    assert_eq!(
        listed(ADMIN),
        BTreeSet::from(["users".to_string(), "row_policies".to_string()])
    );
    let call = "fn f() { Audit::new(acc, \"create\", \"users\", id); }";
    assert_eq!(unlisted(&tree(call)), Vec::<String>::new());
    assert_eq!(unlisted(&tree(call)[1..]).len(), 1);
    let other = "fn f() { Audit::new(acc, \"create\", \"planted\", id); }".to_string();
    for path in [
        "admin/src/a.rs",
        "crates/services/tests/a.rs",
        "crates/arch/src/a.rs",
    ] {
        assert_eq!(logged(&[(path.to_string(), other.clone())]), []);
    }
}
