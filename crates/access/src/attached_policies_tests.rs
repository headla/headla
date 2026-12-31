//! What the members of a role hold through the access policies attached to it (issue #1327), in the server's answers and in the column
//! lists.
//!
//! The closest tests are those of `based_roles_tests.rs`, whose helpers these use. They cannot be extended: no role of theirs has a policy,
//! and one would change what they say about a base alone; the file would also pass the 300-line limit.

use crate::based_roles_tests::{based, limited, may, project};
use crate::decide::tests::{grant, member, role};
use crate::{allowed_columns, Access};
use headla_core::*;

/// The project of these roles and grants with the access policies `reviewing` and `archiving`, and `links` of a role and a policy.
/// The person `u-<role>` is a member of each role.
async fn attached(roles: Vec<Role>, grants: Vec<Grant>, links: &[(&str, &str)]) -> Access {
    let mut snap = project(roles, grants).await.snap;
    let policy = |id: &str| AccessPolicy {
        id: id.into(),
        name: id.into(),
        description: String::new(),
    };
    snap.policies = ["reviewing", "archiving"].map(policy).to_vec();
    let link = |(role, policy): &(&str, &str)| RolePolicy {
        role_id: role.to_string(),
        policy_id: policy.to_string(),
    };
    snap.role_policies = links.iter().map(link).collect();
    built(snap).await
}

async fn built(snap: Snapshot) -> Access {
    match Access::build(snap).await {
        Ok(access) => access,
        Err(e) => panic!("the engine did not build: {e}"),
    }
}

fn on_articles(holder: &str, privilege: &str, effect: &str) -> Grant {
    grant(holder, "articles", privilege, effect)
}

#[tokio::test]
async fn members_hold_the_allows_of_an_attached_policy() {
    let roles = vec![role("writer", false), role("other", false)];
    let grants = vec![
        on_articles("writer", "select", "allow"),
        on_articles("reviewing", "update", "allow"),
        on_articles("archiving", "delete", "allow"),
    ];
    let a = attached(roles, grants, &[("writer", "reviewing")]).await;
    assert_eq!(may(&a, "writer"), ["select", "update"]);
    assert!(may(&a, "other").is_empty());
    let writer = a.caller_for("u-writer");
    assert_eq!(writer.held, ["reviewing"]);
    assert_eq!(
        writer.roles,
        [AUTHENTICATED_ROLE, "writer"],
        "own roles only"
    );
}

/// What a writer may do who has the policies `links`, when `allows` lets its members read and delete articles and `denies` refuses the
/// delete.
async fn writer_may(allows: &str, denies: &str, links: &[(&str, &str)]) -> Vec<&'static str> {
    let grants = vec![
        on_articles(allows, "select", "allow"),
        on_articles(allows, "delete", "allow"),
        on_articles(denies, "delete", "deny"),
    ];
    let access = attached(vec![role("writer", false)], grants, links).await;
    may(&access, "writer")
}

#[tokio::test]
async fn a_deny_in_an_attached_policy_wins_over_an_allow_of_the_role() {
    let detached = writer_may("writer", "reviewing", &[]).await;
    assert_eq!(detached, ["select", "delete"]);
    let links = [("writer", "reviewing")];
    assert_eq!(writer_may("writer", "reviewing", &links).await, ["select"]);
}

#[tokio::test]
async fn a_deny_in_one_policy_wins_over_an_allow_in_another() {
    let both = [("writer", "reviewing"), ("writer", "archiving")];
    for links in [both, [both[1], both[0]]] {
        let left = writer_may("reviewing", "archiving", &links).await;
        assert_eq!(left, ["select"], "{links:?}");
    }
}

#[tokio::test]
async fn a_deny_of_the_role_wins_over_an_allow_of_the_policy() {
    let links = [("writer", "reviewing")];
    assert_eq!(writer_may("reviewing", "writer", &links).await, ["select"]);
}

#[tokio::test]
async fn a_role_based_on_a_role_with_a_policy_holds_the_policy_too() {
    let roles = vec![
        role("writer", false),
        based("lead", "writer"),
        based("chief", "lead"),
    ];
    let grants = vec![
        on_articles("reviewing", "select", "allow"),
        on_articles("archiving", "delete", "allow"),
    ];
    let links = [("writer", "reviewing"), ("lead", "archiving")];
    let a = attached(roles, grants, &links).await;
    assert_eq!(may(&a, "chief"), ["select", "delete"], "at any distance");
    assert_eq!(may(&a, "lead"), ["select", "delete"]);
    // One way: the base gains nothing from a policy of a role based on it.
    assert_eq!(may(&a, "writer"), ["select"]);
}

#[tokio::test]
async fn two_roles_share_one_policy_and_a_change_reaches_both() {
    let roles = vec![role("writer", false), role("lead", false)];
    let grants = vec![on_articles("reviewing", "select", "allow")];
    let links = [("writer", "reviewing"), ("lead", "reviewing")];
    let a = attached(roles, grants, &links).await;
    let mut snap = a.snap.clone();
    snap.grants
        .push(on_articles("reviewing", "update", "allow"));
    // A person in both roles holds the policy once.
    snap.user_roles.push(member("u-both", "writer"));
    snap.user_roles.push(member("u-both", "lead"));
    let changed = built(snap).await;
    for who in ["writer", "lead"] {
        assert_eq!(may(&a, who), ["select"], "{who}");
        assert_eq!(may(&changed, who), ["select", "update"], "{who}");
    }
    assert_eq!(changed.caller_for("u-both").held, ["reviewing"]);
}

#[tokio::test]
async fn the_field_lists_of_role_and_policy_join() {
    let grants = vec![
        limited("writer", "select", &["title"]),
        limited("reviewing", "select", &["status"]),
        limited("writer", "update", &["title"]),
        on_articles("reviewing", "update", "allow"),
    ];
    let roles = vec![role("writer", false)];
    let a = attached(roles, grants, &[("writer", "reviewing")]).await;
    let who = a.caller_for("u-writer");
    let columns = |privilege: &str| allowed_columns(&a, &who, "articles", privilege);
    let both = ["id", "status", "title"].map(String::from).to_vec();
    assert_eq!(columns("select"), Some(both));
    assert_eq!(columns("update"), None, "the policy has every column");
}

/// The lines of the permission engine, which no loader filters: a link to the administrator role would make its members administrators.
#[tokio::test]
async fn the_engine_links_a_role_to_policies_only() {
    let roles = vec![
        role("writer", false),
        role("root", true),
        role(ANON_ROLE, false),
    ];
    let grants = vec![on_articles("reviewing", "select", "allow")];
    let links = [
        ("writer", "root"),
        ("root", "reviewing"),
        (ANON_ROLE, "reviewing"),
        (AUTHENTICATED_ROLE, "reviewing"),
    ];
    let a = attached(roles, grants, &links).await;
    assert!(may(&a, "writer").is_empty());
    assert!(!a.can(&Caller::anon(), "articles", "select"));
    let engine = casbin::MgmtApi::get_grouping_policy(&a.enforcer);
    let linked = |to: &str| {
        engine
            .iter()
            .filter(|l| l[1] == format!("role:{to}"))
            .count()
    };
    assert_eq!((linked("root"), linked("reviewing")), (1, 0), "{engine:?}");
}
