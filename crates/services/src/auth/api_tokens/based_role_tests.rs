//! An API token of a role that is based on another role (issue #1128) or has an access policy (issue #1327).
//!
//! The closest tests are `a_token_works_under_its_role_until_it_is_revoked_or_expires` and
//! `a_token_stops_when_its_maker_is_removed_suspended_or_loses_its_role` (`api_tokens_tests.rs`). They cannot be extended: no role
//! of their project has a base, and that file is at the size limit.

use super::*;
use crate::testing::{grant, role, services, user};
use crate::Services;

/// Notes, and the role `lead`, which may make tokens and write notes and is based on `reader`, who may read them; "l" is a lead.
fn snap() -> Snapshot {
    let lead = Role {
        based_on: Some("reader".into()),
        ..role("lead", false)
    };
    Snapshot {
        collections: vec![crate::testing::collection("notes", vec![])],
        roles: vec![role("reader", false), lead],
        grants: vec![
            grant("reader", "notes", "select", "allow"),
            grant("lead", "notes", "insert", "allow"),
            grant("lead", "headla:tokens", "insert", "allow"),
        ],
        user_roles: vec![member("lead")],
        ..Default::default()
    }
}

fn member(role: &str) -> UserRole {
    UserRole {
        user_id: "l".into(),
        role_id: role.into(),
    }
}

/// The lead makes a token for `role`: its secret.
async fn make(s: &Services, role: &str) -> ApiResult<String> {
    let lead = s.ctx.access().await?.caller_for("l");
    let made = s.api_tokens.create("CI", role, None, &lead).await;
    made.map(|t| t.secret)
}

/// The caller of a request with a token of the role `lead` in the project `snap`, and the permissions there.
async fn token_of_a_lead(snap: Snapshot) -> (Caller, std::sync::Arc<headla_access::Access>) {
    let (s, f) = services(snap);
    f.users.add(user("l", "l@example.com"), &["lead"]);
    let secret = make(&s, "lead").await.unwrap_or_default();
    let who = s.auth.authenticate(Some(&secret), None).await;
    match (who, s.ctx.access().await) {
        (Ok(who), Ok(access)) => (who, access),
        (who, _) => panic!("token refused: {:?}", who.err()),
    }
}

#[tokio::test]
async fn a_token_of_a_based_role_holds_the_base_too() {
    let (who, a) = token_of_a_lead(snap()).await;
    assert_eq!(
        (who.roles.clone(), who.held.clone()),
        (vec!["lead".to_string()], vec!["reader".to_string()])
    );
    assert_eq!(who.claims()["roles"], json!(["lead", "reader"]));
    assert_eq!(a.abilities(&who).privileges("notes"), ["select", "insert"]);
}

/// The closest test is `a_token_of_a_based_role_holds_the_base_too` (above): with a policy it could not show what a base alone gives.
#[tokio::test]
async fn a_token_of_the_role_holds_the_policy() {
    let mut snap = snap();
    snap.policies = vec![AccessPolicy {
        id: "archiving".into(),
        name: "Archiving".into(),
        description: String::new(),
    }];
    snap.role_policies = vec![RolePolicy {
        role_id: "lead".into(),
        policy_id: "archiving".into(),
    }];
    snap.grants
        .push(grant("archiving", "notes", "delete", "allow"));
    let (who, a) = token_of_a_lead(snap).await;
    assert_eq!(who.held, ["archiving", "reader"]);
    assert_eq!(
        who.claims()["roles"],
        json!(["archiving", "lead", "reader"])
    );
    let may = a.abilities(&who).privileges("notes").to_vec();
    assert_eq!(may, ["select", "insert", "delete"]);
}

/// The rules about tokens keep reading the own roles: holding the grants of a base is not holding the role.
#[tokio::test]
async fn a_member_of_a_based_role_neither_makes_nor_keeps_a_token_of_the_base() {
    let (s, f) = services(snap());
    f.users.add(user("l", "l@example.com"), &["lead"]);
    let refused = make(&s, "reader").await;
    assert!(matches!(refused, Err(ApiError::Invalid(_))));
    // Made while the person was a reader too, and refused once they are only a lead.
    let user_roles = |list: Vec<UserRole>| {
        if let Ok(mut snap) = f.snap.snap.lock() {
            snap.user_roles = list;
        }
    };
    user_roles(vec![member("lead"), member("reader")]);
    let secret = make(&s, "reader").await.unwrap_or_default();
    assert!(s.auth.authenticate(Some(&secret), None).await.is_ok());
    user_roles(vec![member("lead")]);
    let after = s.auth.authenticate(Some(&secret), None).await;
    assert!(matches!(after, Err(ApiError::InvalidToken)));
}
