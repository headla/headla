//! Tests of "Based on" (issue #1367): which roles the select offers and what the line under it says.
//!
//! The closest tests are the draft tests in `details_tests.rs`; they cannot be extended: they know a role's name, key and switch, and
//! nothing of the other roles.

use super::super::support::{chain, role};
use super::*;

#[test]
fn the_base_options_leave_out_self_built_in_and_administrator() {
    let this = role("writer", None, None);
    let built_in = Role {
        built_in: true,
        ..role("anon", Some("anonymous"), None)
    };
    let superuser = Role {
        is_superuser: true,
        ..role("root", Some("administrator"), None)
    };
    let named_admin = role("boss", Some("administrator"), None);
    let roles = vec![
        this.clone(),
        role("author", None, None),
        built_in,
        superuser,
        named_admin,
        role("editor", None, None),
    ];
    let offered: Vec<&str> = base_options(&this, &roles)
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(offered, ["author", "editor"]);
    // The built-in roles and the Administrator role are not based on anything: they show no field.
    assert!(base_shown(&this));
    assert!(!base_shown(&roles[2]) && !base_shown(&roles[3]));
}

// Issue #1471 (the wording is that of #1476). The closest test is `the_base_options_leave_out_self_built_in_and_administrator` above; it
// cannot be extended, because it is about the choices of the select, and this reads the line under it.
#[test]
fn the_help_names_the_level_that_wins_as_the_table_does() {
    let roles = chain();
    assert_eq!(
        base_help("author", &roles),
        "Members also get everything AUTHOR may do. What is Blocked there stays blocked."
    );
    let none = "Members get only what this role grants itself.";
    assert_eq!(base_help("", &roles), none);
    assert_eq!(base_help("gone", &roles), none);
}
