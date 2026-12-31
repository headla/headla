//! Tests of the policies pages (issue #1328): the tabs of a policy page, its menu, and what the delete of a policy in use shows.

use super::actions::{delete_policy_now, save_now};
use super::page::{menu_entries, note_of, tabs};
use crate::api::fake;
use crate::app::state::Rights;
use crate::features::access;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::AccessPolicy;
use serde_json::json;

// Closest test: `the_menu_of_a_role_offers_only_what_the_person_may_do` (`roles/head.rs`); it cannot be extended, because the tabs
// and the menu of a policy are another page's own, and a role's page keeps its Members and Two-factor tabs.
#[test]
fn a_policy_page_has_no_members_and_no_two_factor_tab() {
    let keys: Vec<String> = tabs().into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys, ["permissions"]);
    let labels: Vec<String> = tabs().into_iter().map(|(_, l)| l).collect();
    assert_eq!(labels, ["Permissions"]);
    let all = Rights::from(|_| true);
    assert_eq!(menu_entries(all), ["policy-rename", "policy-delete-header"]);
    assert!(
        menu_entries(Rights::default()).is_empty(),
        "a reader gets no menu"
    );
}

// Closest test: `two_factor_and_role_delete_read_the_abilities_again` (`roles/actions_tests.rs`, 299 lines, so no room to extend it); it
// drives the delete of a role, and this drives the delete of a policy that a role still uses.
#[test]
fn the_delete_refusal_of_a_policy_in_use_is_shown() {
    let why = "This policy is used by 2 roles. Detach it first.";
    fake::answer(
        409,
        json!({"status": 409, "detail": why, "code": "CONFLICT", "errors": []}),
    );
    let done = fake::run(|st| async move {
        let confirm = Signal::new(true);
        delete_policy_now(st, "p-1".into(), confirm).await;
        let errors: Vec<String> = st
            .toasts
            .peek()
            .iter()
            .filter(|t| t.error)
            .map(|t| t.text.clone())
            .collect();
        (errors, *st.version.peek(), confirm())
    });
    let (errors, reloads, still_asking) = done.unwrap_or_default();
    assert_eq!(
        errors,
        [why],
        "the server's reason is shown as it is worded"
    );
    assert_eq!(reloads, 0, "nothing changed, so nothing reloads");
    assert!(!still_asking, "the question is closed");
    let asked = fake::asked();
    assert_eq!(
        (asked[0].method.as_str(), asked[0].path.as_str()),
        ("DELETE", "/access-policies/p-1")
    );
}

// Closest test: `the_delete_refusal_of_a_policy_in_use_is_shown` above drives the delete; this drives the rename (same fake server, same
// shape), which needs its own body check: a rename sends only what the person changed, so another person's new description stays.
#[test]
fn a_rename_sends_only_the_values_that_changed() {
    fake::answer(204, serde_json::Value::Null);
    let was = headla_wire::access::AccessPolicy {
        id: "p-1".into(),
        name: "Reviewing".into(),
        description: "Reads".into(),
        roles: vec![],
    };
    let done = fake::run(|st| async move {
        let (open, error) = (Signal::new(true), Signal::new(String::new()));
        save_now(
            st,
            Some(was),
            "Checking".into(),
            "Reads".into(),
            open,
            error,
        )
        .await;
    });
    assert!(done.is_some());
    let asked = fake::asked();
    assert_eq!(asked[0].method, "PATCH");
    assert_eq!(asked[0].body, Some(json!({"name": "Checking"})));
}

// Closest test: `a_rename_sends_only_the_values_that_changed` above (same fake server and `save_now`); it checks the body, this
// checks where the person is afterwards, which needs a create and a closed dialog too.
#[test]
fn only_a_create_with_its_dialog_open_goes_to_the_policy() {
    let go = |existing: Option<AccessPolicy>, dialog_open: bool| {
        fake::answer(
            if existing.is_some() { 204 } else { 201 },
            if existing.is_some() {
                serde_json::Value::Null
            } else {
                json!({"data": {"id": "p-9", "name": "N", "description": "", "roles": []}})
            },
        );
        fake::run(|st| async move {
            let (open, error) = (Signal::new(dialog_open), Signal::new(String::new()));
            let before = st.route.peek().clone();
            save_now(st, existing, "N".into(), "".into(), open, error).await;
            (before, st.route.peek().clone())
        })
    };
    let was = AccessPolicy {
        id: "p-1".into(),
        name: "Old".into(),
        ..Default::default()
    };
    let to_p9 = Route::Access(access::Route::Policies(Some("p-9".into())));
    let (before, after) = go(Some(was), true).expect("the run finished");
    assert_eq!(after, before, "a rename stays where it is");
    let (_, after) = go(None, true).expect("the run finished");
    assert_eq!(after, to_p9, "a create opens the policy");
    let (before, after) = go(None, false).expect("the run finished");
    assert_eq!(
        after, before,
        "a closed dialog does not pull the person back"
    );
}

// Closest test: `the_menu...` tabs test above has no note; the note is a new pure function of the policy.
#[test]
fn the_note_says_nothing_applies_only_while_no_role_holds_the_policy() {
    let policy = |n: usize| AccessPolicy {
        roles: (0..n).map(|i| format!("r{i}")).collect(),
        ..Default::default()
    };
    assert_eq!(
        note_of(&policy(0)),
        "Gives nothing until it is attached to a role."
    );
    // A policy can be attached to a role only (`/roles/{id}/access-policies/{policy}`), so no language may name a person.
    for (file, person) in [
        (include_str!("../../../../../locales/en.ftl"), "person"),
        (include_str!("../../../../../locales/ar.ftl"), "بشخص"),
    ] {
        let line = file
            .lines()
            .find(|l| l.starts_with("access-policies-gives-nothing ="))
            .expect("the key exists");
        assert!(!line.contains(person), "names a person: {line}");
    }
    assert_eq!(note_of(&policy(1)), "Used by 1 role.");
    assert_eq!(note_of(&policy(3)), "Used by 3 roles.");
}
