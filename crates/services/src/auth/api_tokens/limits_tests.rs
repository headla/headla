//! An API token never frees its maker of a limit of their other roles (issue #1854).
//!
//! The closest tests are `managing_tokens_needs_grants_and_a_token_never_grants_more_than_its_maker_has` and
//! `a_token_stops_when_its_maker_is_removed_suspended_or_loses_its_role` (`api_tokens_tests.rs`). They cannot be extended: no role of
//! their project has a limit, and that file is at the size limit.

use super::*;
use crate::testing::{grant, role, services, user, Fakes};
use crate::Services;

/// Notes that an editor may read and make tokens for; `blocked` may not read them, `office` works from one network only, and `reader`
/// has no limit.
fn snap() -> Snapshot {
    let office = Role {
        ip_allow: vec!["203.0.113.0/24".into()],
        ..role("office", false)
    };
    Snapshot {
        collections: vec![crate::testing::collection("notes", vec![])],
        roles: vec![
            role("admin", true),
            role("editor", false),
            role("reader", false),
            role("blocked", false),
            office,
        ],
        grants: vec![
            grant("editor", "notes", "select", "allow"),
            grant("editor", "headla:tokens", "insert", "allow"),
            grant("reader", "notes", "select", "allow"),
            grant("blocked", "notes", "select", "deny"),
        ],
        ..Default::default()
    }
}

/// The project, where the person "e" holds the roles `roles`.
fn project(roles: &[&str]) -> (Services, Fakes) {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), roles);
    hold(&f, roles);
    (s, f)
}

/// From now on "e" holds `roles` and no other.
fn hold(f: &Fakes, roles: &[&str]) {
    let held = roles.iter().map(|role| UserRole {
        user_id: "e".into(),
        role_id: role.to_string(),
    });
    f.snap.snap.lock().unwrap().user_roles = held.collect();
}

/// "e" makes a token for `role`: its secret.
async fn make(s: &Services, role: &str) -> ApiResult<String> {
    let e = s.ctx.access().await?.caller_for("e");
    let made = s.api_tokens.create("CI", role, None, &e).await;
    made.map(|t| t.secret)
}

/// Is a request with `secret` from inside the network taken?
async fn works(s: &Services, secret: &str) -> bool {
    let from = Some("203.0.113.7".to_string());
    match s.auth.authenticate(Some(secret), from).await {
        Ok(_) => true,
        Err(ApiError::InvalidToken) => false,
        Err(e) => panic!("refused with another error: {e}"),
    }
}

#[tokio::test]
async fn no_token_is_made_for_a_role_that_lacks_a_limit_of_another_role_of_its_maker() {
    for other in ["blocked", "office"] {
        let (s, f) = project(&["editor", other]);
        let refused = make(&s, "editor").await.unwrap_err();
        assert_eq!(refused.status(), 400, "{other}");
        let errors = refused.field_errors();
        assert_eq!((errors.len(), errors[0].field.as_str()), (1, "role"));
        assert!(errors[0].message.contains("Another role of yours"));
        assert!(f.api_tokens.tokens.lock().unwrap().is_empty(), "{other}");
        assert!(make(&s, other).await.is_ok(), "{other} has the limit");
    }
    for own in [&["editor"][..], &["editor", "reader"]] {
        let (s, _f) = project(own);
        assert!(make(&s, "editor").await.is_ok(), "{own:?}");
    }
}

#[tokio::test]
async fn a_token_stops_while_its_maker_holds_a_role_with_a_limit_it_lacks() {
    let (s, f) = project(&["editor"]);
    let secret = make(&s, "editor").await.unwrap();
    assert!(works(&s, &secret).await);
    for other in ["blocked", "office"] {
        hold(&f, &["editor", other]);
        assert!(!works(&s, &secret).await, "{other} given");
        hold(&f, &["editor"]);
        assert!(works(&s, &secret).await, "{other} taken away");
    }
    hold(&f, &["editor", "reader"]);
    assert!(works(&s, &secret).await, "a role without a limit");
}

/// The closest test, `a_token_stops_while_its_maker_holds_a_role_with_a_limit_it_lacks`, gives the maker the role with the limit and
/// takes it away; nobody can take the signed-in role away, so here the grants change (issue #1888).
#[tokio::test]
async fn a_block_of_the_signed_in_role_counts_until_the_role_of_the_token_has_it_too() {
    let (s, f) = project(&["editor"]);
    let secret = make(&s, "editor").await.unwrap();
    let block = |role: &str| {
        let deny = grant(role, "notes", "delete", "deny");
        f.snap.snap.lock().unwrap().grants.push(deny);
    };
    block(AUTHENTICATED_ROLE);
    assert!(!works(&s, &secret).await, "a block for everyone");
    let refused = make(&s, "editor").await.unwrap_err();
    let errors = refused.field_errors();
    assert_eq!((errors.len(), errors[0].field.as_str()), (1, "role"));
    assert!(errors[0].message.contains("\"Signed in\" counts too"));
    block("editor");
    assert!(works(&s, &secret).await, "the role has the block too");
    assert!(make(&s, "editor").await.is_ok());
}

#[tokio::test]
async fn the_tokens_of_an_administrator_of_nobody_and_of_a_deleted_maker_are_as_before() {
    let (s, f) = project(&["admin", "blocked", "office"]);
    let secret = make(&s, "editor").await.unwrap();
    assert!(works(&s, &secret).await, "made by an administrator");
    hold(&f, &["editor", "blocked"]);
    assert!(!works(&s, &secret).await, "no administrator any more");
    let made_by = |person: Option<&str>| {
        f.api_tokens.tokens.lock().unwrap()[0].person = person.map(String::from);
    };
    made_by(None);
    assert!(works(&s, &secret).await, "made by no person");
    made_by(Some("e"));
    hold(&f, &["editor"]);
    assert!(works(&s, &secret).await);
    f.users.users.lock().unwrap().clear();
    assert!(!works(&s, &secret).await, "maker deleted");
}
