//! What a member of a role holds through the roles it is based on (issue #1128), in the server's answers and in the column lists,
//! and the two-factor rule of those roles, which binds the member too (issue #1197).
//!
//! The closest tests are `deny_beats_allow` and `built_in_roles_and_superusers` (`decide.rs`) and `a_grant_without_columns_allows_all`
//! (`columns.rs`). They cannot be extended: they share projects whose roles have no base, and a base there would change what every
//! other test of those files says about roles that stand alone.

use crate::decide::tests::{grant, member, role};
use crate::enforcer::role_subject;
use crate::{allowed_columns, Access};
use headla_core::*;
use headla_testroot::watchdog::finishes_within;

/// The role `id`, based on the role `base`.
pub(crate) fn based(id: &str, base: &str) -> Role {
    Role {
        based_on: Some(base.into()),
        ..role(id, false)
    }
}

/// A read or write grant of `columns` of the articles.
pub(crate) fn limited(role: &str, privilege: &str, columns: &[&str]) -> Grant {
    Grant {
        columns: Some(columns.iter().map(|c| c.to_string()).collect()),
        ..grant(role, "articles", privilege, "allow")
    }
}

/// A project with these roles and grants on the articles, where the person `u-<role>` is a member of each role.
pub(crate) async fn project(roles: Vec<Role>, grants: Vec<Grant>) -> Access {
    let user_roles = roles
        .iter()
        .map(|r| member(&format!("u-{}", r.id), &r.id))
        .collect();
    let snap = Snapshot {
        roles,
        grants,
        user_roles,
        collections: vec![Collection {
            collection: "articles".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    match Access::build(snap).await {
        Ok(access) => access,
        Err(e) => panic!("the engine did not build: {e}"),
    }
}

/// `role` with two-factor sign-in required.
fn strict(role: Role) -> Role {
    Role {
        require_two_factor: true,
        ..role
    }
}

/// Must the member of `role` use two-factor sign-in?
fn must(access: &Access, role: &str) -> bool {
    access.requires_two_factor(&access.caller_for(&format!("u-{role}")).roles)
}

/// What the member of `role` may do on the articles.
pub(crate) fn may(access: &Access, role: &str) -> Vec<&'static str> {
    let who = access.caller_for(&format!("u-{role}"));
    access.abilities(&who).privileges("articles").to_vec()
}

#[tokio::test]
async fn a_member_of_a_based_role_may_do_what_the_base_allows() {
    let a = project(
        vec![
            role("writer", false),
            based("lead", "writer"),
            based("chief", "lead"),
        ],
        vec![
            grant("writer", "articles", "select", "allow"),
            grant("lead", "articles", "update", "allow"),
            grant("chief", "articles", "delete", "allow"),
        ],
    )
    .await;
    assert_eq!(may(&a, "lead"), ["select", "update"]);
    assert_eq!(may(&a, "chief"), ["select", "update", "delete"]);
    let chief = a.caller_for("u-chief");
    assert_eq!(chief.held, ["lead", "writer"]);
    assert_eq!(chief.roles, [AUTHENTICATED_ROLE, "chief"], "own roles only");
}

#[tokio::test]
async fn a_member_of_the_base_gains_nothing_from_a_role_based_on_it() {
    let a = project(
        vec![role("writer", false), based("lead", "writer")],
        vec![
            grant("writer", "articles", "select", "allow"),
            grant("lead", "articles", "update", "allow"),
        ],
    )
    .await;
    assert_eq!(may(&a, "writer"), ["select"]);
    assert!(a.caller_for("u-writer").held.is_empty());
}

#[tokio::test]
async fn a_deny_on_the_base_refuses_although_the_own_role_allows() {
    let a = project(
        vec![role("writer", false), based("lead", "writer")],
        vec![
            grant("lead", "articles", "select", "allow"),
            grant("lead", "articles", "delete", "allow"),
            grant("writer", "articles", "delete", "deny"),
        ],
    )
    .await;
    assert_eq!(may(&a, "lead"), ["select"]);
}

#[tokio::test]
async fn a_deny_on_the_own_role_refuses_although_the_base_allows() {
    let a = project(
        vec![role("writer", false), based("lead", "writer")],
        vec![
            grant("writer", "articles", "select", "allow"),
            grant("writer", "articles", "delete", "allow"),
            grant("lead", "articles", "delete", "deny"),
        ],
    )
    .await;
    assert_eq!(may(&a, "lead"), ["select"]);
    assert_eq!(may(&a, "writer"), ["select", "delete"]);
}

#[tokio::test]
async fn the_columns_of_own_role_and_base_join() {
    let a = project(
        vec![role("writer", false), based("lead", "writer")],
        vec![
            limited("writer", "select", &["title"]),
            limited("lead", "select", &["status"]),
            limited("lead", "update", &["status"]),
            grant("writer", "articles", "update", "allow"),
        ],
    )
    .await;
    let columns = |role: &str, privilege: &str| {
        let who = a.caller_for(&format!("u-{role}"));
        allowed_columns(&a, &who, "articles", privilege)
    };
    let list = |names: &[&str]| Some(names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
    assert_eq!(columns("lead", "select"), list(&["id", "status", "title"]));
    assert_eq!(columns("writer", "select"), list(&["id", "title"]));
    assert_eq!(columns("lead", "update"), None, "the base has every column");
}

#[tokio::test]
async fn a_planted_base_on_the_administrator_role_gives_nothing() {
    let mut root = role("root", true);
    root.based_on = Some("writer".into());
    let a = project(
        vec![role("writer", false), root, based("lead", "root")],
        vec![grant("writer", "articles", "select", "allow")],
    )
    .await;
    // The administrator holds no more, and a role based on the administrator role becomes no administrator.
    assert!(a.caller_for("u-root").held.is_empty());
    let lead = a.caller_for("u-lead");
    assert!(!lead.superuser && lead.held.is_empty());
    assert!(may(&a, "lead").is_empty());
    let links = casbin::MgmtApi::get_grouping_policy(&a.enforcer);
    let root_links: Vec<_> = links
        .iter()
        .filter(|l| l[0] == role_subject("root"))
        .collect();
    assert_eq!(root_links, [&[role_subject("root"), "superuser".into()]]);
}

#[test]
fn a_planted_loop_gives_the_union_and_no_more() {
    finishes_within(30, "the permissions of a loop of three roles", || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else {
            panic!("no runtime");
        };
        runtime.block_on(async {
            let a = project(
                vec![
                    based("a", "b"),
                    based("b", "c"),
                    based("c", "a"),
                    role("other", false),
                ],
                vec![
                    grant("a", "articles", "select", "allow"),
                    grant("b", "articles", "insert", "allow"),
                    grant("c", "articles", "update", "allow"),
                    grant("other", "articles", "delete", "allow"),
                ],
            )
            .await;
            for id in ["a", "b", "c"] {
                assert_eq!(may(&a, id), ["select", "insert", "update"], "{id}");
            }
            assert_eq!(may(&a, "other"), ["delete"]);
        });
    });
}

/// The closest test is `built_in_roles_and_superusers` (`decide.rs`): see the top of this file.
#[tokio::test]
async fn two_factor_of_a_base_is_required_of_a_member_of_the_based_role() {
    let mut writer = strict(role("writer", false));
    writer.key = Some("writers".into());
    let mut lead = based("lead", "writer");
    lead.key = Some("leads".into());
    let roles = vec![writer, lead, based("chief", "lead"), role("other", false)];
    let a = project(roles, vec![]).await;
    assert!(must(&a, "lead") && must(&a, "chief"), "at any distance");
    assert!(!must(&a, "other"));
    let both = ["other".to_string(), "lead".to_string()];
    assert!(a.requires_two_factor(&both), "one of several roles");
    // A new account names its roles by their keys too, and its password rule asks this function.
    assert!(a.requires_two_factor(&["leads".to_string()]));
}

/// The closest test is `a_member_of_the_base_gains_nothing_from_a_role_based_on_it` (above): its roles require nothing.
#[tokio::test]
async fn two_factor_of_a_based_role_is_not_required_of_members_of_the_base() {
    let roles = vec![role("writer", false), strict(based("lead", "writer"))];
    let a = project(roles, vec![]).await;
    assert!(must(&a, "lead") && !must(&a, "writer"));
}

/// The closest test is `a_planted_loop_gives_the_union_and_no_more` (above): with a rule on one of its roles it could not show that
/// a loop without any requires nothing.
#[test]
fn a_planted_loop_requires_two_factor_when_any_role_in_it_does() {
    finishes_within(30, "the two-factor rule of a loop of three roles", || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else {
            panic!("no runtime");
        };
        runtime.block_on(async {
            for one in ["a", "b", "c", "none"] {
                let looped = [("a", "b"), ("b", "c"), ("c", "a")].map(|(id, base)| Role {
                    require_two_factor: id == one,
                    ..based(id, base)
                });
                let a = project(looped.to_vec(), vec![]).await;
                for id in ["a", "b", "c"] {
                    assert_eq!(must(&a, id), one != "none", "{id}, required by {one}");
                }
            }
        });
    });
}
