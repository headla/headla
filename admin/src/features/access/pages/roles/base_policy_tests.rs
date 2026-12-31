//! Tests of the cells that come from an access policy (issue #1369): which source a cell names, where that source is managed, and how
//! an own grant meets a wider allow of a policy or base.
//!
//! The closest tests are the ones of a base in `joined_tests.rs` (their helpers are used here); they cannot be extended because
//! they build roles with a base chain only, no access policies, and that file would pass 300 lines.

use super::super::level::Level;
use super::super::support::{chain, role};
use super::tests::grant_of;
use super::*;

/// An access policy (issue #1369) with the given id; its name is the id in capitals.
fn named(id: &str) -> AccessPolicy {
    AccessPolicy {
        id: id.into(),
        name: id.to_uppercase(),
        ..AccessPolicy::default()
    }
}

/// `role` with the access policies `ids` attached.
fn with_policies(mut role: Role, ids: &[&str]) -> Role {
    role.access_policies = ids.iter().map(|s| s.to_string()).collect();
    role
}

#[test]
fn a_cell_from_a_policy_shows_its_level_and_source() {
    let roles = vec![with_policies(role("staff", None, None), &["reader"])];
    let grants = vec![grant_of("reader", "articles", "select", "allow")];
    let names = [named("reader")];
    let got = inherited(
        &roles,
        &grants,
        &[],
        &names,
        "staff",
        ("articles", "select"),
    )
    .expect("comes from the policy");
    assert_eq!(
        (
            got.level,
            got.sources[0].name.as_str(),
            got.sources[0].policy
        ),
        (Level::All, "READER", true)
    );
    // Another cell, and a policy that is not attached: nothing comes from it.
    assert!(inherited(
        &roles,
        &grants,
        &[],
        &names,
        "staff",
        ("articles", "delete")
    )
    .is_none());
    let loose = vec![role("staff", None, None)];
    assert!(inherited(
        &loose,
        &grants,
        &[],
        &names,
        "staff",
        ("articles", "select")
    )
    .is_none());
}

#[test]
fn a_no_from_any_policy_wins_in_the_cell() {
    let roles = vec![with_policies(
        role("staff", None, None),
        &["reader", "banned"],
    )];
    let grants = vec![
        grant_of("reader", "articles", "select", "allow"),
        grant_of("banned", "articles", "select", "deny"),
    ];
    let names = [named("reader"), named("banned")];
    let got = inherited(
        &roles,
        &grants,
        &[],
        &names,
        "staff",
        ("articles", "select"),
    )
    .expect("shown");
    assert_eq!(
        (got.level, got.sources[0].id.as_str(), got.sources[0].policy),
        (Level::Blocked, "banned", true)
    );
    // The same deny beats an allow the role has of its own, as the server does; an own deny is the role's own cell.
    let own = vec![
        grant_of("staff", "articles", "select", "allow"),
        grants[1].clone(),
    ];
    let blocked = inherited(&roles, &own, &[], &names, "staff", ("articles", "select"));
    assert_eq!(
        blocked.map(|b| (b.level, b.own, b.role_name)),
        Some((Level::Blocked, Level::All, "STAFF".to_string()))
    );
    let denied = vec![
        grant_of("staff", "articles", "select", "deny"),
        grants[1].clone(),
    ];
    assert!(inherited(
        &roles,
        &denied,
        &[],
        &names,
        "staff",
        ("articles", "select")
    )
    .is_none());
}

#[test]
fn a_policy_of_a_base_reaches_the_role_and_names_the_policy() {
    let roles = vec![
        role("staff", None, Some("lead")),
        with_policies(role("lead", None, None), &["reader"]),
    ];
    let grants = vec![grant_of("reader", "articles", "select", "allow")];
    let got = inherited(
        &roles,
        &grants,
        &[],
        &[named("reader")],
        "staff",
        ("articles", "select"),
    )
    .expect("through the base");
    // READER is attached to `lead`, the base, so the page of `lead` is where the policy is managed.
    assert_eq!(
        (
            got.sources[0].name.as_str(),
            got.sources[0].policy,
            got.sources[0].holder.as_str()
        ),
        ("READER", true, "lead")
    );
}

/// A grant of `owner` on `articles`/`select` limited to some columns: the level Some.
fn limited(owner: &str) -> Grant {
    Grant {
        columns: Some(vec!["title".into()]),
        ..grant_of(owner, "articles", "select", "allow")
    }
}

/// The `articles`/`select` cell of `staff`, with the access policies `names` known.
fn cell_of(roles: &[Role], grants: &[Grant], names: &[AccessPolicy]) -> Option<Inherited> {
    inherited(roles, grants, &[], names, "staff", ("articles", "select"))
}

#[test]
fn an_own_some_meets_a_wider_allow_of_a_policy_and_shows_the_wider_one() {
    let roles = vec![with_policies(role("staff", None, None), &["reader"])];
    let grants = vec![
        limited("staff"),
        grant_of("reader", "articles", "select", "allow"),
    ];
    let names = [named("reader")];
    let got = cell_of(&roles, &grants, &names).expect("the policy is wider than the own grant");
    assert_eq!(
        (
            got.level,
            got.sources[0].name.as_str(),
            got.own,
            got.sources[0].holder.as_str()
        ),
        (Level::All, "READER", Level::Some, "staff")
    );
    // A policy that is not wider leaves the own cell alone: own All stays, and a policy of Some under an own All shows nothing.
    let narrow = vec![
        grant_of("staff", "articles", "select", "allow"),
        limited("reader"),
    ];
    assert!(cell_of(&roles, &narrow, &names).is_none());
    // The same for a wider allow of the base.
    let based = vec![role("staff", None, Some("lead")), role("lead", None, None)];
    let wide = vec![
        limited("staff"),
        grant_of("lead", "articles", "select", "allow"),
    ];
    let got = cell_of(&based, &wide, &[]).expect("base");
    assert_eq!(
        (got.level, got.own, got.sources[0].policy),
        (Level::All, Level::Some, false)
    );
}

#[test]
fn a_cell_without_an_own_grant_is_not_marked_own() {
    let roles = vec![with_policies(role("staff", None, None), &["reader"])];
    let grants = vec![grant_of("reader", "articles", "select", "allow")];
    let got = cell_of(&roles, &grants, &[named("reader")]).expect("from the policy");
    assert_eq!((got.own, got.adds), (Level::No, false));
}

#[test]
fn the_holder_of_a_base_cell_is_the_base_itself() {
    let plain = vec![role("staff", None, Some("lead")), role("lead", None, None)];
    let from_base = vec![grant_of("lead", "articles", "select", "allow")];
    let got = cell_of(&plain, &from_base, &[]).expect("base");
    assert_eq!(got.sources[0].holder, "lead");
}

// The closest tests are the ones above, one case each through `inherited`; this is the whole rule, every pair, so that no case is left
// out.
#[test]
fn every_pair_of_own_level_and_source_level_has_one_answer() {
    use Level::{All, Blocked, No, Some as Limited};
    let set = |owner: &str, level: Level| match level {
        No => None,
        Limited => Some(limited(owner)),
        All => Some(grant_of(owner, "articles", "select", "allow")),
        Blocked => Some(grant_of(owner, "articles", "select", "deny")),
    };
    let roles = [with_policies(role("staff", None, None), &["reader"])];
    // The columns are the level of the source: none, Some, All, Blocked. None: the role itself decides the cell.
    let table = [
        (No, [None, Some(Limited), Some(All), Some(Blocked)]),
        (Limited, [None, None, Some(All), Some(Blocked)]),
        (All, [None, None, None, Some(Blocked)]),
        (Blocked, [None, None, None, None]),
    ];
    for (own, row) in table {
        for (source, want) in [No, Limited, All, Blocked].into_iter().zip(row) {
            let grants: Vec<Grant> = [set("staff", own), set("reader", source)]
                .into_iter()
                .flatten()
                .collect();
            let got = cell_of(&roles, &grants, &[named("reader")]);
            assert_eq!(
                got.map(|g| (g.level, g.own)),
                want.map(|level| (level, own)),
                "own {own:?}, source {source:?}"
            );
        }
    }
}

// The closest test is `the_widest_allow_of_the_chain_wins_over_a_nearer_narrower_one` (`joined_tests.rs`), where the levels differ.
#[test]
fn of_two_bases_that_say_the_same_the_nearest_is_named() {
    let grants = [
        grant_of("author", "articles", "select", "allow"),
        grant_of("lead", "articles", "select", "allow"),
    ];
    let got = cell_of(&chain(), &grants, &[]).expect("from a base");
    let ids: Vec<&str> = got.sources.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["lead"]);
}

// Issue #1558. The closest test is `the_access_of_a_role_counts_its_bases_and_joins_their_rules` (`joined_tests.rs`); it cannot be
// extended, because its roles have bases and no access policies, and it is near the 60 lines of a test.
#[test]
fn the_plain_words_count_the_policies_of_the_role_and_of_its_base() {
    let roles = [
        with_policies(role("staff", None, Some("lead")), &["reader"]),
        with_policies(role("lead", None, None), &["banned"]),
    ];
    let grants = [
        grant_of("staff", "articles", "select", "allow"),
        grant_of("banned", "articles", "select", "deny"),
        grant_of("reader", "authors", "select", "allow"),
    ];
    let (held, _) = access_of(&roles, (&grants, &[]), "staff");
    let said: Vec<(&str, &str)> = held
        .iter()
        .map(|g| (g.collection.as_str(), g.effect.as_str()))
        .collect();
    assert_eq!(said, [("articles", "deny"), ("authors", "allow")]);
    let names = [named("reader"), named("banned")];
    let counted = sources_that_count(&roles, &names, &grants, "staff");
    assert_eq!(counted, ["READER", "BANNED"], "the nearest first");
}
