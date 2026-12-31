//! The chain of bases of a role, and the bases of several roles together (issue #1096).
//!
//! The closest tests are `a_role_is_named_by_its_id_or_its_key` (`access/role_tests.rs`), which looks at one role alone, and
//! `a_role_is_named_by_its_name_and_not_by_its_id_in_the_sentences` (`model/rename/impact_tests.rs`), whose snapshot has one role.
//! Neither can be extended: a chain needs several roles that name each other, and no test of either file is about what a role holds.

use super::*;
use crate::access::{AccessPolicy, Role, RolePolicy, ANON_ROLE, AUTHENTICATED_ROLE};
use headla_testroot::watchdog::finishes_within;

/// A snapshot with one plain role for each `(id, base)`; an empty base is none.
fn snap(roles: &[(&str, &str)]) -> Snapshot {
    let role = |(id, base): &(&str, &str)| Role {
        name: id.to_string(),
        key: None,
        is_superuser: false,
        based_on: (!base.is_empty()).then(|| base.to_string()),
        ..Role::administrator(id)
    };
    Snapshot {
        roles: roles.iter().map(role).collect(),
        ..Default::default()
    }
}

/// [`snap`] with the role `id` made the administrator.
fn with_administrator(roles: &[(&str, &str)], id: &str) -> Snapshot {
    let mut s = snap(roles);
    for r in s.roles.iter_mut().filter(|r| r.id == id) {
        r.is_superuser = true;
    }
    s
}

/// `s` with the access policies `p1`, `p2` and `p3`, and these links of a role and a policy.
fn attached(mut s: Snapshot, links: &[(&str, &str)]) -> Snapshot {
    let policy = |id: &str| AccessPolicy {
        id: id.into(),
        name: id.into(),
        description: String::new(),
    };
    s.policies = ["p1", "p2", "p3"].map(policy).to_vec();
    let link = |(role, policy): &(&str, &str)| RolePolicy {
        role_id: role.to_string(),
        policy_id: policy.to_string(),
    };
    s.role_policies = links.iter().map(link).collect();
    s
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

const NONE: [&str; 0] = [];

#[test]
fn a_role_without_a_base_holds_nothing_more() {
    let s = snap(&[("editor", ""), ("author", "editor")]);
    assert_eq!(s.base_chain("editor"), NONE);
    assert_eq!(s.held(&ids(&["editor"])), NONE);
}

#[test]
fn a_chain_of_three_lists_both_bases_nearest_first() {
    // The nearest base sorts last, so an answer in the order of the ids fails.
    let s = snap(&[("a", ""), ("lead", "z"), ("z", "a")]);
    assert_eq!(s.base_chain("lead"), ["z", "a"]);
}

#[test]
fn a_loop_of_two_ends_and_lists_each_role_once() {
    finishes_within(10, "a loop of two roles", || {
        let s = snap(&[("a", "b"), ("b", "a")]);
        assert_eq!(s.base_chain("a"), ["b"]);
        assert_eq!(s.base_chain("b"), ["a"]);
    });
}

#[test]
fn a_loop_of_three_ends_and_lists_each_role_once() {
    finishes_within(10, "a loop of three roles", || {
        let s = snap(&[("a", "b"), ("b", "c"), ("c", "a"), ("d", "a")]);
        assert_eq!(s.base_chain("a"), ["b", "c"]);
        // A chain that enters the loop from outside passes each of its roles once.
        assert_eq!(s.base_chain("d"), ["a", "b", "c"]);
    });
}

#[test]
fn a_base_that_does_not_exist_ends_the_chain() {
    let s = snap(&[("a", "b"), ("b", "gone")]);
    assert_eq!(s.base_chain("a"), ["b"]);
    assert_eq!(s.base_chain("b"), NONE);
    assert_eq!(s.base_chain("gone"), NONE);
}

#[test]
fn a_chain_never_passes_into_an_administrator_role() {
    let s = with_administrator(
        &[("a", "b"), ("b", "root"), ("root", "c"), ("c", "")],
        "root",
    );
    assert_eq!(s.base_chain("a"), ["b"]);
    assert_eq!(s.base_chain("b"), NONE);
    assert_eq!(s.base_chain("root"), NONE, "nor does it start from one");
}

#[test]
fn a_chain_never_starts_from_or_reaches_a_built_in_role() {
    for built_in in [ANON_ROLE, AUTHENTICATED_ROLE] {
        let s = snap(&[("a", "b"), ("b", built_in), (built_in, "c"), ("c", "")]);
        assert_eq!(s.base_chain("a"), ["b"]);
        assert_eq!(s.base_chain(built_in), NONE);
    }
}

#[test]
fn held_of_two_roles_is_sorted_and_without_repeats() {
    let s = snap(&[("a", "z"), ("b", "m"), ("z", "m"), ("m", "")]);
    assert_eq!(s.held(&ids(&["a", "b"])), ["m", "z"]);
}

#[test]
fn held_never_lists_one_of_the_given_roles() {
    let s = snap(&[("a", "b"), ("b", "c"), ("c", "")]);
    assert_eq!(s.held(&ids(&["a", "b"])), ["c"]);
    assert_eq!(s.held(&ids(&["b", "a"])), ["c"], "in any order");
}

// New tests (issue #1327): the closest, `held_of_two_roles_is_sorted_and_without_repeats`, says what the bases alone give; a policy in its
// project would change that answer.
#[test]
fn held_adds_the_policies_of_the_own_roles_and_of_their_bases() {
    let links = [("a", "p2"), ("a", "p1"), ("b", "p2"), ("z", "p3")];
    let s = attached(
        snap(&[("a", ""), ("b", "q"), ("q", "z"), ("z", "")]),
        &links,
    );
    assert_eq!(
        s.held(&ids(&["a"])),
        ["p1", "p2"],
        "in the order of the ids"
    );
    assert_eq!(s.held(&ids(&["b"])), ["p2", "p3", "q", "z"]);
    assert_eq!(s.held(&ids(&["b", "a"])), ["p1", "p2", "p3", "q", "z"]);
    assert_eq!(s.held(&ids(&["q", "gone"])), ["p3", "z"]);
    assert_eq!(s.base_chain("b"), ["q", "z"], "a policy is no base");
}

#[test]
fn the_built_in_roles_and_the_administrator_take_no_policy() {
    let links = [
        (ANON_ROLE, "p1"),
        (AUTHENTICATED_ROLE, "p2"),
        ("root", "p3"),
    ];
    let roles = [(ANON_ROLE, ""), (AUTHENTICATED_ROLE, ""), ("root", "")];
    let s = attached(with_administrator(&roles, "root"), &links);
    for (role, _) in links {
        assert_eq!(s.held(&ids(&[role])), NONE, "{role}");
    }
}

/// The administrator role in place of a policy would make every member an administrator.
#[test]
fn a_link_to_anything_but_a_policy_gives_nothing() {
    let links = [("a", "root"), ("a", "b"), ("a", "gone"), ("p1", "p2")];
    let roles = [("a", ""), ("b", ""), ("root", "")];
    let s = attached(with_administrator(&roles, "root"), &links);
    assert_eq!(s.held(&ids(&["a"])), NONE);
    assert_eq!(s.held(&ids(&["p1"])), NONE);
}

// Issue #1368. Closest test: `held_adds_the_policies_of_the_own_roles_and_of_their_bases` above, which asks for the holdings of roles; this
// one reads the same links from either side alone, without a base in between.
#[test]
fn the_links_are_read_from_the_role_and_from_the_policy() {
    let links = [("a", "p1"), ("b", "p1"), ("b", "p2"), ("b", "gone")];
    let s = attached(snap(&[("a", "b"), ("b", "")]), &links);
    assert_eq!(s.attached_to("b").collect::<Vec<_>>(), ["p1", "p2"]);
    assert_eq!(s.attached_to("a").collect::<Vec<_>>(), ["p1"], "its own");
    assert_eq!(s.roles_with("p1").collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(s.roles_with("p2").collect::<Vec<_>>(), ["b"]);
    assert_eq!(s.roles_with("p3").collect::<Vec<_>>(), NONE);
}
