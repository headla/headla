//! Tests of the address list of a role.
//!
//! The closest tests are those of `decide.rs`, which ask whether a grant allows a privilege. They cannot be extended: this rule
//! reads no grant and asks about an address, which no grant knows.

use super::*;
use headla_testroot::watchdog::finishes_within;

fn role(id: &str, list: &[&str]) -> Role {
    Role {
        ip_allow: list.iter().map(|n| n.to_string()).collect(),
        is_superuser: false,
        key: None,
        ..Role::administrator(id)
    }
}

fn based(id: &str, base: &str, list: &[&str]) -> Role {
    Role {
        based_on: Some(base.into()),
        ..role(id, list)
    }
}

/// The roles of the tests, each with its list; the last four are based on another role (issue #1197).
fn snapshot() -> Snapshot {
    Snapshot {
        roles: vec![
            role("anywhere", &[]),
            role("office", &["203.0.113.0/24", "2001:db8::/32"]),
            role("desk", &["203.0.113.9"]),
            role("broken", &["the office", "203.0.113.0/99"]),
            role("half", &["the office", "203.0.113.0/24"]),
            role(ANON_ROLE, &["198.51.100.1"]),
            role(AUTHENTICATED_ROLE, &["198.51.100.1"]),
            based("clerk", "office", &[]),
            based("trainee", "clerk", &[]),
            based("night desk", "anywhere", &["203.0.113.9"]),
            based("front desk", "office", &["203.0.113.9", "198.51.100.7"]),
        ],
        ..Default::default()
    }
}

/// Is a caller with `roles` allowed from `address` ("" for one that is not known)?
fn allowed(roles: &[&str], address: &str) -> bool {
    let own: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
    let address = (!address.is_empty()).then(|| address.parse().unwrap());
    address_allowed(&snapshot(), &own, address)
}

const INSIDE: &str = "203.0.113.200";
const OUTSIDE: &str = "198.51.100.7";

#[test]
fn an_empty_list_allows_any_address() {
    assert!(allowed(&["anywhere"], INSIDE) && allowed(&["anywhere"], OUTSIDE));
    assert!(allowed(&[], OUTSIDE), "no role, no list");
    assert!(allowed(&["gone"], OUTSIDE), "a role that is not there");
}

#[test]
fn an_address_inside_is_allowed() {
    assert!(allowed(&["office"], INSIDE));
    assert!(allowed(&["office"], "2001:db8::1"), "the second network");
    assert!(allowed(&["office"], "::ffff:203.0.113.200"));
}

#[test]
fn an_address_outside_is_refused() {
    assert!(!allowed(&["office"], OUTSIDE));
    assert!(!allowed(&["office"], "2001:db9::1"));
}

#[test]
fn with_two_roles_the_strictest_wins() {
    for roles in [["office", "desk"], ["desk", "office"]] {
        assert!(!allowed(&roles, INSIDE), "only one list holds it");
        assert!(allowed(&roles, "203.0.113.9"), "both lists hold it");
    }
    for roles in [["anywhere", "office"], ["office", "anywhere"]] {
        assert!(
            !allowed(&roles, OUTSIDE),
            "a role without a list opens nothing"
        );
        assert!(allowed(&roles, INSIDE));
    }
}

#[test]
fn no_known_address_is_refused_when_a_list_applies_and_allowed_when_none_does() {
    assert!(!allowed(&["office"], "") && !allowed(&["anywhere", "office"], ""));
    assert!(allowed(&["anywhere"], ""));
}

#[test]
fn a_list_on_the_public_or_the_signed_in_role_is_ignored() {
    assert!(allowed(&[ANON_ROLE], OUTSIDE) && allowed(&[ANON_ROLE], ""));
    assert!(allowed(&[AUTHENTICATED_ROLE, "anywhere"], OUTSIDE));
    assert!(allowed(&[AUTHENTICATED_ROLE, "office"], INSIDE));
}

#[test]
fn an_entry_that_does_not_parse_matches_nothing() {
    assert!(!allowed(&["broken"], INSIDE) && !allowed(&["broken"], OUTSIDE));
    assert!(allowed(&["half"], INSIDE), "its other entry still counts");
    assert!(!allowed(&["half"], OUTSIDE));
}

/// The closest tests are `an_address_outside_is_refused` and `with_two_roles_the_strictest_wins` (above), whose roles have no base.
#[test]
fn the_address_list_of_a_base_refuses_a_member_of_the_based_role_from_outside() {
    for role in ["clerk", "trainee"] {
        assert!(
            !allowed(&[role], OUTSIDE) && !allowed(&[role], ""),
            "{role}"
        );
        assert!(allowed(&[role], INSIDE), "{role}");
        assert!(!allowed(&["anywhere", role], OUTSIDE), "{role}");
    }
    // The strictest wins: the own list and the list of the base must both hold the address.
    assert!(allowed(&["front desk"], "203.0.113.9"));
    assert!(!allowed(&["front desk"], INSIDE), "only the base holds it");
    assert!(!allowed(&["front desk"], OUTSIDE), "only the own list does");
}

/// The closest test is `an_empty_list_allows_any_address` (above), whose roles are the base of nothing with a list.
#[test]
fn the_address_list_of_a_based_role_does_not_bind_members_of_the_base() {
    assert!(!allowed(&["night desk"], OUTSIDE));
    assert!(allowed(&["anywhere"], OUTSIDE) && allowed(&["anywhere"], ""));
}

// The tests of `check_list` (issue #1272). The closest ones, above, ask who a saved list lets in; none of them saves a list.

/// What `check_list` makes of `entries` for `role`, saved by a caller who holds `own` and comes from `address` ("": not known).
fn checked(
    entries: &[&str],
    role: &str,
    own: &[&str],
    address: &str,
) -> Result<Vec<String>, String> {
    let entries: Vec<String> = entries.iter().map(|e| e.to_string()).collect();
    let caller = Caller {
        roles: own.iter().map(|r| r.to_string()).collect(),
        ip: (!address.is_empty()).then(|| address.to_string()),
        ..Caller::anon()
    };
    let snapshot = snapshot();
    let role = snapshot.role(role).unwrap();
    check_list(&snapshot, &entries, role, &caller).map_err(|e| {
        let errors = e.field_errors();
        assert_eq!((errors.len(), errors[0].field.as_str()), (1, "ip_allow"));
        errors[0].message.clone()
    })
}

#[test]
fn a_checked_list_is_in_normal_form_without_repeats() {
    let given = ["203.0.113.7", "203.0.113.9/24", "203.0.113.0/24", "::1"];
    let kept = checked(&given, "office", &[], "").unwrap();
    assert_eq!(kept, ["203.0.113.7/32", "203.0.113.0/24", "::1/128"]);
}

#[test]
fn an_entry_that_is_no_network_is_named() {
    let said = checked(&["203.0.113.0/24", "the office"], "office", &[], "").unwrap_err();
    assert_eq!(said, "\"the office\" is not an IP address or range.");
}

#[test]
fn more_than_a_hundred_entries_are_refused() {
    let entries: Vec<String> = (0..101).map(|n| format!("203.0.113.{n}")).collect();
    let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
    let kept = checked(&entries[..100], "office", &[], "").unwrap();
    assert_eq!(kept.len(), 100);
    let said = checked(&entries, "office", &[], "").unwrap_err();
    assert!(said.contains("at most 100"), "{said}");
}

#[test]
fn a_list_on_the_public_or_the_signed_in_role_is_refused() {
    for role in [ANON_ROLE, AUTHENTICATED_ROLE] {
        let said = checked(&["203.0.113.0/24"], role, &[], INSIDE).unwrap_err();
        assert!(said.contains("public role"), "{said}");
        assert_eq!(checked(&[], role, &[role], INSIDE), Ok(vec![]), "no list");
    }
}

#[test]
fn a_caller_who_holds_the_role_keeps_their_own_address_in_the_list() {
    let list = ["192.0.2.1", "203.0.113.0/24"];
    let own = ["anywhere", "office"];
    assert!(checked(&list, "office", &own, INSIDE).is_ok());
    assert!(checked(&list, "office", &own, "192.0.2.1").is_ok());
    assert!(checked(&list, "office", &["trainee"], INSIDE).is_ok());
    for address in [OUTSIDE, ""] {
        let said = checked(&list, "office", &own, address).unwrap_err();
        assert!(said.contains("you hold this role"), "{address:?}: {said}");
        assert_eq!(checked(&[], "office", &own, address), Ok(vec![]));
        assert!(checked(&list, "desk", &own, address).is_ok(), "not held");
        // The list of a base binds the members of the roles based on it too (issue #1197), never the other way round.
        for based in ["clerk", "trainee"] {
            assert!(checked(&list, "office", &[based], address).is_err());
            assert!(checked(&list, based, &["office"], address).is_ok());
        }
    }
}

/// Issue #1346. The closest test is `the_address_list_of_a_base_refuses_a_member_of_the_based_role_from_outside` (above): the chains of
/// its roles end, and a loop needs a time limit, so that one that is followed for ever fails instead of hanging.
#[test]
fn a_planted_loop_binds_every_member_to_the_address_list_of_any_role_in_it() {
    finishes_within(30, "the address lists of a loop of three roles", || {
        for one in ["a", "b", "c", "none"] {
            let list = |id: &str| {
                if id == one {
                    &["203.0.113.0/24"][..]
                } else {
                    &[]
                }
            };
            let looped = [("a", "b"), ("b", "c"), ("c", "a")];
            let snapshot = Snapshot {
                roles: looped.map(|(id, base)| based(id, base, list(id))).to_vec(),
                ..Default::default()
            };
            for id in ["a", "b", "c"] {
                let from = |ip: &str| address_allowed(&snapshot, &[id.into()], ip.parse().ok());
                assert!(from(INSIDE), "{id}, list on {one}");
                assert_eq!(from(OUTSIDE), one == "none", "{id}, list on {one}");
            }
        }
    });
}
