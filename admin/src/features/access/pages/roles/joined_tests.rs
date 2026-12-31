//! Tests of what a role and its bases give together (issues #1367, #1471): what a cell of the Access table says, and the grants the plain
//! words are made from.
//!
//! The closest tests are the cell tests in `level_tests.rs` (`level_of`); they cannot be extended: they know one role's own grants and
//! nothing of a chain of bases.

use super::super::level::{level_of, Level};
use super::super::support::{chain, grant, role};
use super::*;

/// A grant of the role `owner` (the shared helper makes them for `editor`).
pub(super) fn grant_of(owner: &str, coll: &str, privilege: &str, effect: &str) -> Grant {
    Grant {
        role: owner.into(),
        ..grant(coll, privilege, effect, None)
    }
}

/// The level of an inherited cell and the ids of the bases it names.
fn said(got: &Inherited) -> (Level, Vec<&str>) {
    let ids = got.sources.iter().map(|b| b.id.as_str());
    (got.level, ids.collect())
}

/// What the select cell of the articles of `staff` takes from its bases.
fn read_of_staff(grants: &[Grant]) -> Option<Inherited> {
    inherited(&chain(), grants, &[], &[], "staff", ("articles", "select"))
}

#[test]
fn an_inherited_cell_shows_the_level_of_the_base() {
    let roles = chain();
    let grants = vec![grant_of("author", "articles", "select", "allow")];
    let got = inherited(&roles, &grants, &[], &[], "staff", ("articles", "select"))
        .expect("comes from the base");
    // The level comes from the nearest base that has a grant of its own, two steps away here; the note names that base.
    assert_eq!(
        (said(&got), got.sources[0].name.as_str()),
        ((Level::All, vec!["author"]), "AUTHOR")
    );
    // Not inherited: another cell, a role with no base, and the base's own cell.
    assert!(inherited(&roles, &grants, &[], &[], "staff", ("articles", "delete")).is_none());
    assert!(inherited(&roles, &grants, &[], &[], "author", ("articles", "select")).is_none());
    assert!(inherited(
        &roles[..1],
        &grants,
        &[],
        &[],
        "staff",
        ("articles", "select")
    )
    .is_none());
}

#[test]
fn an_own_deny_over_an_inherited_allow_shows_no() {
    // "No" of the issue is the role's own answer: its deny (Blocked) or its own set level wins, and the cell shows it, not the base.
    let roles = vec![
        role("staff", None, Some("author")),
        role("author", None, None),
    ];
    let grants = vec![
        grant_of("author", "articles", "select", "allow"),
        grant_of("staff", "articles", "select", "deny"),
    ];
    assert!(inherited(&roles, &grants, &[], &[], "staff", ("articles", "select")).is_none());
    assert_eq!(
        level_of(&grants, &[], "staff", "articles", "select"),
        Level::Blocked
    );
}

#[test]
fn a_loop_of_bases_ends() {
    let roles = vec![role("a", None, Some("b")), role("b", None, Some("a"))];
    assert!(inherited(&roles, &[], &[], &[], "a", ("articles", "select")).is_none());
}

#[test]
fn a_deny_anywhere_in_the_chain_shows_blocked_from_that_base() {
    // Server rule (`a_deny_on_the_base_refuses_although_the_own_role_allows`): the whole chain is joined and a deny wins.
    let roles = chain();
    let grants = vec![
        grant_of("lead", "articles", "select", "allow"),
        grant_of("author", "articles", "select", "deny"),
    ];
    let got =
        inherited(&roles, &grants, &[], &[], "staff", ("articles", "select")).expect("from a base");
    assert_eq!(said(&got), (Level::Blocked, vec!["author"]));
}

#[test]
fn the_widest_allow_of_the_chain_wins_over_a_nearer_narrower_one() {
    let roles = chain();
    let mut limited = grant_of("lead", "articles", "select", "allow");
    limited.columns = Some(vec!["title".into()]);
    let grants = vec![limited, grant_of("author", "articles", "select", "allow")];
    let got =
        inherited(&roles, &grants, &[], &[], "staff", ("articles", "select")).expect("from a base");
    assert_eq!(said(&got), (Level::All, vec!["author"]));
}

// Issue #1471. The closest test is `a_deny_anywhere_in_the_chain_shows_blocked_from_that_base` above; it cannot be extended, because its
// role has no grant of its own, and this is about an own allow that must not hide what the server does.
#[test]
fn an_own_allow_does_not_hide_a_deny_or_a_wider_allow_of_the_base() {
    let own = grant_of("staff", "articles", "select", "allow");
    let deny = grant_of("author", "articles", "select", "deny");
    let got = read_of_staff(&[own.clone(), deny]).expect("the deny of the base wins");
    assert_eq!(said(&got), (Level::Blocked, vec!["author"]));

    let mut some = own.clone();
    some.columns = Some(vec!["title".into()]);
    let all = grant_of("lead", "articles", "select", "allow");
    let got = read_of_staff(&[some, all.clone()]).expect("the base allows more");
    assert_eq!(said(&got), (Level::All, vec!["lead"]));
    assert!(!got.fills, "it gives more fields");

    // The same fields, but every item where the role has a rule.
    let edit = |owner: &str| grant_of(owner, "articles", "update", "allow");
    let (roles, grants) = (chain(), [edit("staff"), edit("lead")]);
    let (rules, cell) = ([rule_of("staff", "draft")], ("articles", "update"));
    let got = inherited(&roles, &grants, &rules, &[], "staff", cell).expect("more items");
    assert_eq!(said(&got), (Level::All, vec!["lead"]));
    assert!(!got.fills, "it gives more items");

    // The base adds nothing: the cell is the role's own.
    assert!(read_of_staff(&[own, all]).is_none());
}

/// A row policy of `owner` for the edit of the articles: the items where the status is `status`.
fn rule_of(owner: &str, status: &str) -> Policy {
    Policy {
        role: owner.into(),
        collection: "articles".into(),
        privilege: "update".into(),
        using: Some(status_is(status)),
        ..Policy::default()
    }
}

fn status_is(status: &str) -> Value {
    json!({ "status": { "_eq": status } })
}

// Issue #1471. The closest test is `an_own_allow_does_not_hide_a_deny_or_a_wider_allow_of_the_base` above; it cannot be extended, because
// one of its two sides decides alone, and here both have limits and the bases that add to them are named.
#[test]
fn limits_of_the_role_and_its_bases_add_up_and_name_the_bases_that_add() {
    let listed = |owner: &str, fields: &[&str]| Grant {
        columns: Some(fields.iter().map(|f| f.to_string()).collect()),
        ..grant_of(owner, "articles", "select", "allow")
    };
    let got = read_of_staff(&[
        listed("staff", &["title"]),
        listed("lead", &["body"]),
        listed("author", &["status"]),
    ])
    .expect("the bases add fields");
    assert_eq!(said(&got), (Level::Some, vec!["lead", "author"]));
    assert!(got.adds, "the role allows some itself");
    let got = read_of_staff(&[listed("lead", &["body"]), listed("author", &["body"])]);
    let got = got.expect("only from the bases");
    assert_eq!(
        said(&got),
        (Level::Some, vec!["lead"]),
        "the nearest is enough"
    );
    assert!(!got.adds);
    // The same fields in another order add nothing.
    let own = listed("staff", &["title", "body"]);
    assert!(read_of_staff(&[own, listed("lead", &["body", "title"])]).is_none());
}

// Issue #1471. The closest test is `limits_of_the_role_and_its_bases_add_up_and_name_the_bases_that_add` above; it cannot be extended,
// because it reads the level of a cell, and this reads the grants and rules themselves, which the plain words need.
#[test]
fn the_access_of_a_role_counts_its_bases_and_joins_their_rules() {
    let of = |grants: &[Grant], rules: &[Policy]| access_of(&chain(), (grants, rules), "staff");
    let edits = |owner: &str| grant_of(owner, "articles", "update", "allow");
    let (grants, rules) = of(
        &[edits("staff"), edits("author")],
        &[rule_of("staff", "draft"), rule_of("author", "review")],
    );
    assert_eq!((grants.len(), rules.len()), (1, 1));
    assert_eq!(
        (grants[0].role.as_str(), rules[0].role.as_str()),
        ("staff", "staff")
    );
    let either = json!({ "_or": [status_is("draft"), status_is("review")] });
    assert_eq!((&rules[0].using, &rules[0].check), (&Some(either), &None));
    // A base with no rule reaches every item, and one rule in both is that rule.
    assert!(of(
        &[edits("staff"), edits("lead")],
        &[rule_of("staff", "draft")]
    )
    .1
    .is_empty());
    let twice = [rule_of("staff", "draft"), rule_of("lead", "draft")];
    let (_, rules) = of(&[edits("staff"), edits("lead")], &twice);
    assert_eq!(rules[0].using, Some(status_is("draft")));
    // What only a base has is the role's too, a deny as well; a role outside the chain counts for nothing.
    let others = [
        grant_of("author", "pages", "select", "deny"),
        grant_of("other", "pages", "delete", "allow"),
    ];
    let (grants, _) = of(&others, &[]);
    assert_eq!(grants.len(), 1);
    assert_eq!(
        (grants[0].role.as_str(), grants[0].effect.as_str()),
        ("staff", "deny")
    );
}

// Issue #1471. The closest test is the one above; it cannot be extended, because it is near the 60 lines of a test.
#[test]
fn what_a_base_fills_in_counts_and_the_oldest_grant_decides() {
    let filling = |owner: &str, id: i64, status: &str| Grant {
        id,
        presets: json!({ "status": status }).as_object().cloned(),
        ..grant_of(owner, "articles", "insert", "allow")
    };
    let grants = [filling("staff", 9, "draft"), filling("lead", 4, "review")];
    let (joined, _) = access_of(&chain(), (&grants, &[]), "staff");
    assert_eq!(joined[0].presets, grants[1].presets);
    let own = grant_of("staff", "articles", "insert", "allow");
    let got = inherited(
        &chain(),
        &[own, grants[1].clone()],
        &[],
        &[],
        "staff",
        ("articles", "insert"),
    );
    let got = got.expect("the base fills a field in");
    assert_eq!(said(&got), (Level::Some, vec!["lead"]));
    assert!(!got.adds, "the role itself says All");
    assert!(got.fills, "it gives no more items or fields");
}

// Issue #1471. The closest test is `the_access_of_a_role_counts_its_bases_and_joins_their_rules` above; it cannot be extended, because it
// is about the grants that come out, and this is about which bases the box names.
#[test]
fn only_a_base_with_a_level_of_its_own_is_named() {
    let named = |grants: &[Grant]| sources_that_count(&chain(), &[], grants, "staff");
    let own = grant_of("staff", "articles", "select", "allow");
    let base = grant_of("author", "articles", "select", "deny");
    assert!(named(std::slice::from_ref(&own)).is_empty());
    assert_eq!(named(&[own, base.clone()]), ["AUTHOR"]);
    let lead = grant_of("lead", "authors", "select", "allow");
    assert_eq!(
        named(&[base, lead]),
        ["LEAD", "AUTHOR"],
        "the nearest first"
    );
}

// Issue #1471. The closest test is `only_a_base_with_a_level_of_its_own_is_named` above; it cannot be extended, because its roles have no
// access policies.
#[test]
fn a_policy_of_the_role_and_of_its_base_is_named_once_where_it_is_nearest() {
    let mut roles = chain();
    roles[0].access_policies = vec!["reader".into()];
    roles[1].access_policies = vec!["reader".into()];
    let names = [AccessPolicy {
        id: "reader".into(),
        name: "READER".into(),
        ..AccessPolicy::default()
    }];
    let grants = [
        grant_of("reader", "articles", "select", "allow"),
        grant_of("lead", "authors", "select", "allow"),
    ];
    assert_eq!(
        sources_that_count(&roles, &names, &grants, "staff"),
        ["READER", "LEAD"]
    );
    let cell = ("articles", "select");
    let got = inherited(&roles, &grants, &[], &names, "staff", cell).expect("from the policy");
    assert_eq!(
        (got.ids().as_str(), got.sources[0].holder.as_str()),
        ("reader", "staff")
    );
    assert!(!got.fills, "the role has no grant of its own");
}
