//! Tests of the comparison of a token's role with the other roles of its maker (issue #1854).
//!
//! The closest tests are `with_two_roles_the_strictest_wins` (`address_tests.rs`) and `deny_beats_allow` (`decide.rs`). They cannot be
//! extended: they ask what one caller may do, and this rule compares two sets of roles and allows nothing by itself.

use super::*;
use headla_core::*;

fn role(id: &str, base: Option<&str>, list: &[&str]) -> Role {
    Role {
        is_superuser: false,
        key: None,
        based_on: base.map(String::from),
        ip_allow: list.iter().map(|n| n.to_string()).collect(),
        ..Role::administrator(id)
    }
}

const OFFICE: &[&str] = &["203.0.113.0/24", "2001:db8::/32"];

/// Editors may delete articles. `blocked` may not, nor may `trainee`, which is based on it, and `archivist`, by an access policy.
fn snapshot() -> Snapshot {
    let deny =
        |holder: &str, on: &str, privilege: &str| Grant::whole(holder, on, privilege, "deny");
    Snapshot {
        roles: vec![
            role(ANON_ROLE, None, &["198.51.100.1"]),
            role(AUTHENTICATED_ROLE, None, &["198.51.100.1"]),
            role("editor", None, &[]),
            role("reader", None, &[]),
            role("blocked", None, &[]),
            role("trainee", Some("blocked"), &[]),
            role("archivist", None, &[]),
            role("no reads", None, &[]),
            role("no pages", None, &[]),
            role("office", None, OFFICE),
            role("clerk", Some("office"), &[]),
            role("branch", None, &["2001:db8::/32", "203.0.113.0/24"]),
            role("desk", None, &["203.0.113.0/24"]),
            role("home", None, &["198.51.100.7/32", "203.0.113.0/24"]),
            role("till", None, &["203.0.113.9/32", "2001:db8:7::/48"]),
            role("tills", None, &["203.0.113.9/32", "198.51.100.7/32"]),
            role("city", None, &["203.0.0.0/16"]),
            role("typo", None, &["the office"]),
        ],
        policies: vec![AccessPolicy {
            id: "keep".into(),
            name: "Keep".into(),
            description: String::new(),
        }],
        role_policies: vec![RolePolicy {
            role_id: "archivist".into(),
            policy_id: "keep".into(),
        }],
        grants: vec![
            Grant::whole("editor", "articles", "delete", "allow"),
            Grant::whole("reader", "articles", "select", "allow"),
            deny("blocked", "articles", "delete"),
            deny("keep", "articles", "delete"),
            deny("no reads", "articles", "select"),
            deny("no pages", "pages", "delete"),
            // Stored before issue #576: a block of the public role applies to nobody.
            deny(ANON_ROLE, "articles", "delete"),
        ],
        ..Default::default()
    }
}

/// Would a token for `role`, made by a person with the roles `own`, be free of a limit of theirs?
fn escapes(own: &[&str], role: &str) -> bool {
    let own: Vec<String> = own.iter().map(|r| r.to_string()).collect();
    escapes_limits(&snapshot(), &own, role)
}

#[test]
fn roles_without_a_limit_of_their_own_free_a_token_of_nothing() {
    assert!(!escapes(&["editor"], "editor"));
    assert!(!escapes(&["editor", "reader"], "editor"), "only allows");
    let built_in = [ANON_ROLE, AUTHENTICATED_ROLE, "editor"];
    assert!(!escapes(&built_in, "editor"), "limits that never apply");
}

#[test]
fn a_block_of_another_role_is_escaped_unless_the_chosen_role_has_it() {
    for other in ["blocked", "trainee", "archivist"] {
        assert!(escapes(&["editor", other], "editor"), "{other}");
        assert!(!escapes(&["editor", other], other), "{other} has it");
    }
    // The same block counts, whoever it comes from: the role, a role it is based on or an access policy.
    assert!(!escapes(&["blocked", "trainee", "archivist"], "blocked"));
    assert!(!escapes(&["blocked", "trainee", "archivist"], "trainee"));
    assert!(!escapes(&["blocked", "trainee", "archivist"], "archivist"));
    // A block of something else is no replacement, of another action or another collection.
    assert!(escapes(&["blocked", "no reads"], "no reads"));
    assert!(escapes(&["blocked", "no pages"], "no pages"));
}

#[test]
fn a_block_of_the_signed_in_role_binds_the_maker_too() {
    let mut snapshot = snapshot();
    let block = Grant::whole(AUTHENTICATED_ROLE, "articles", "delete", "deny");
    snapshot.grants.push(block);
    let own = [AUTHENTICATED_ROLE.to_string(), "editor".to_string()];
    assert!(escapes_limits(&snapshot, &own, "editor"));
}

#[test]
fn an_address_list_of_another_role_is_escaped_unless_the_chosen_role_has_it() {
    for other in ["office", "clerk"] {
        assert!(escapes(&["editor", other], "editor"), "{other}");
        assert!(!escapes(&["editor", other], other), "{other} has it");
    }
    assert!(!escapes(&["office", "clerk"], "clerk"), "from its base");
    assert!(!escapes(&["office", "branch"], "branch"), "another order");
    // A list with fewer networks opens nothing; one with another network does.
    assert!(!escapes(&["office", "desk"], "desk"));
    assert!(escapes(&["office", "desk"], "office"));
    assert!(escapes(&["office", "home"], "home"));
    // What counts is the addresses, not how they are written (issue #1888): a narrower network lies inside a wider one.
    assert!(!escapes(&["office", "till"], "till"), "narrower");
    assert!(escapes(&["office", "till"], "office"), "wider");
    assert!(escapes(&["office", "city"], "city"), "wider");
    assert!(escapes(&["office", "tills"], "tills"), "one is outside");
    // An entry that is no network allows no address, so it opens nothing and holds nothing.
    assert!(!escapes(&["office", "typo"], "typo"));
    assert!(escapes(&["typo", "desk"], "desk"));
}
