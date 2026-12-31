//! Tests of the management pages: the entries the folder declares, what each one needs and where it is listed.

use super::*;
use crate::features::settings;
use crate::i18n::text;
use crate::router::Need;

/// The area of the system an entry's page needs a right on (`users`, `schema`, ...): its system resource without `headla:` (issue #544).
fn area(e: &NavEntry) -> Option<String> {
    match (e.route)().needs() {
        Need::Grant(on, _) => on.strip_prefix("headla:").map(str::to_string),
        Need::Anyone => None,
    }
}

/// The entries as (test id, label, what they need, address), in order.
const WANT: [(&str, &str, &str, &str); 11] = [
    ("nav-users", "Users", "users", "/admin/users"),
    ("nav-activity", "Activity", "activity", "/admin/activity"),
    ("nav-model", "Data model", "schema", "/admin/model"),
    ("nav-roles", "Roles & permissions", "roles", "/admin/roles"),
    ("nav-policies", "Policies", "roles", "/admin/policies"),
    ("nav-tokens", "API tokens", "tokens", "/admin/tokens"),
    ("nav-webhooks", "Webhooks", "webhooks", "/admin/webhooks"),
    ("nav-jobs", "Background jobs", "jobs", "/admin/jobs"),
    (
        "nav-settings",
        "Project settings",
        "settings",
        "/admin/settings",
    ),
    (
        "nav-providers",
        "Sign-in providers",
        "settings",
        "/admin/sign-in-providers",
    ),
    ("nav-server", "Server status", "settings", "/admin/server"),
];

#[test]
fn the_sidebar_lists_the_same_pages_in_the_same_order_with_the_same_needs() {
    let seen: Vec<(&str, String, Option<String>, String)> = all()
        .iter()
        .map(|e| (e.testid, text(e.label, &[]), area(e), (e.route)().path()))
        .collect();
    let want: Vec<(&str, String, Option<String>, String)> = WANT
        .iter()
        .map(|(id, label, needs, path)| {
            (
                *id,
                label.to_string(),
                Some(needs.to_string()),
                path.to_string(),
            )
        })
        .collect();
    assert_eq!(seen, want);
}

#[test]
fn users_and_activity_are_entries_of_the_sidebar_and_the_hub_holds_the_setup_pages() {
    let ids = |list: Vec<&NavEntry>| list.iter().map(|e| e.testid).collect::<Vec<_>>();
    assert_eq!(
        ids(in_sidebar(&allowed(|_| true))),
        ["nav-users", "nav-activity"]
    );
    let hub: Vec<&NavEntry> = all().into_iter().filter(|e| e.group != MAIN).collect();
    assert_eq!(
        ids(hub),
        [
            "nav-model",
            "nav-roles",
            "nav-policies",
            "nav-tokens",
            "nav-webhooks",
            "nav-jobs",
            "nav-settings",
            "nav-providers",
            "nav-server"
        ]
    );
    assert!(entry_of("users").is_none() && entry_of("activity").is_none());
    assert_eq!(entry_of("roles").map(|e| e.testid), Some("nav-roles"));
    // Server status has an entry of its own in the System group of the hub (issue #342), marked while it is open.
    let server = Route::Settings(settings::Route::Server).section();
    assert_eq!(entry_of(&server).map(|e| e.testid), Some("nav-server"));
    assert_eq!(
        first_allowed(&allowed(|_| true)).map(|e| e.testid),
        Some("nav-model")
    );
}

/// What a person who may use only the system area `area` (any privilege on `headla:<area>`) is allowed.
fn only(area: &'static str) -> impl Fn(&Need) -> bool {
    move |n| matches!(n, Need::Grant(on, _) if on.strip_prefix("headla:") == Some(area))
}

#[test]
fn a_person_who_may_manage_only_users_has_users_in_the_sidebar_and_no_settings_entry() {
    let only_users = allowed(only("users"));
    let sidebar: Vec<&str> = in_sidebar(&only_users).iter().map(|e| e.testid).collect();
    assert_eq!(sidebar, ["nav-users"]);
    assert!(first_allowed(&only_users).is_none());
    let settings_only = allowed(only("settings"));
    assert!(in_sidebar(&settings_only).is_empty());
    assert_eq!(
        first_allowed(&settings_only).map(|e| e.testid),
        Some("nav-settings")
    );
}

#[test]
fn the_role_matrix_lists_its_system_rows_in_the_order_of_the_navigation() {
    let rows: Vec<&str> = headla_core::access::resources::all()
        .iter()
        .map(|r| r.id.trim_start_matches("headla:"))
        .collect();
    let mut nav: Vec<String> = all().iter().filter_map(|e| area(e)).collect();
    // Server status needs what Project settings needs (issue #342): one row of the matrix stands for both entries, which follow each other.
    nav.dedup();
    assert_eq!(rows, nav);
}

// The closest test is `the_role_matrix_lists_its_system_rows_in_the_order_of_the_navigation` above; it checks the rows, not the groups.
#[test]
fn every_area_is_under_the_group_of_the_first_entry_that_needs_it() {
    // Issue #360: the privileges table takes its headings from the group of each area, and the navigation from the group of each entry, so
    // the two agree. Server status shares the area of Project settings and is listed under System, so only the first entry counts.
    for r in headla_core::access::resources::all() {
        let first = all()
            .into_iter()
            .find(|e| area(e).is_some_and(|n| format!("headla:{n}") == r.id))
            .map(|e| e.group);
        assert_eq!(first, Some(r.group), "{}", r.id);
    }
}

#[test]
fn every_entry_opens_a_page_that_is_called_what_the_entry_is() {
    for e in all().into_iter().filter(|e| e.testid != "nav-tokens") {
        let title = (e.route)().title();
        assert!(
            title == text(e.label, &[]) || title == "Data model",
            "{}: {title}",
            e.testid
        );
    }
}

#[test]
fn a_page_is_found_by_its_test_id_and_an_unknown_one_is_not() {
    assert_eq!(find("nav-jobs").map(|e| e.group), Some("system"));
    assert!(find("nav-nothing").is_none());
}

#[test]
fn the_entries_come_in_the_order_they_declare() {
    let orders: Vec<u32> = all().iter().map(|e| e.order).collect();
    assert!(orders.windows(2).all(|w| w[0] < w[1]), "{orders:?}");
    assert_eq!(orders.len(), WANT.len());
}

// Issue #544: a management page is never open to everyone. The closest test is
// `the_sidebar_lists_the_same_pages_in_the_same_order_with_the_same_needs`, which names today's entries one by one; this one goes over
// whatever the folder holds, so a new entry whose page needs nothing, or an action the server does not know, fails here.
#[test]
fn every_entry_needs_a_privilege_on_a_system_resource() {
    for e in all() {
        let need = (e.route)().needs();
        let Need::Grant(on, privilege) = &need else {
            panic!("{}: its page is open to everyone", e.testid);
        };
        let known = headla_core::access::resources::all()
            .into_iter()
            .any(|r| r.id == on && r.actions.contains(privilege));
        assert!(
            known,
            "{}: {need:?} is no action of a system resource",
            e.testid
        );
    }
}

// Closest test: `users_and_activity_are_entries_of_the_sidebar_and_the_hub_holds_the_setup_pages` (above) filters by "may use everything";
// this one needs a person who may only read the roles (issue #1328: Policies is for a person who may manage them).
#[test]
fn a_person_who_only_reads_roles_gets_no_policies_entry() {
    let ids = |list: Vec<&NavEntry>| list.iter().map(|e| e.testid).collect::<Vec<_>>();
    let reader =
        |need: &Need| matches!(need, Need::Grant(on, p) if on == "headla:roles" && *p == "select");
    let seen = ids(allowed(reader));
    assert!(
        seen.contains(&"nav-roles") && !seen.contains(&"nav-policies"),
        "{seen:?}"
    );
    let manager = |need: &Need| matches!(need, Need::Grant(on, _) if on == "headla:roles");
    assert!(ids(allowed(manager)).contains(&"nav-policies"));
}
