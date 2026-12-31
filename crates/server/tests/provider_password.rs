//! An account a provider made has no password (issue #127; ASVS 5.0.0 V6.2): it can add one after signing in again with the provider,
//! and it never loses its last way to sign in, nor does the last administrator (issue #508). A ticket made up, or one already used, proves nothing.

mod common;

use common::providers::{access_of, count, enable, fresh_ticket, identities, rig, sign_in, Rig};
use common::{login, send, Answer};
use headla_testkit::provider_server::Person;
use headla_testkit::with_env;
use serde_json::{json, Value};

const PASSWORD: &str = "correct-horse-battery-staple-91";

async fn post(rig: &Rig, path: &str, access: &str, body: Value) -> Answer {
    send(&rig.s, "POST", path, Some(access), body).await
}

/// A person the provider made an account for, signed in: (rig, access token, id of the linked provider).
async fn maker(rig: &Rig) -> (String, i64) {
    enable(
        rig,
        "google",
        json!({"signup_enabled": true, "signup_role": "editor"}),
    )
    .await;
    rig.idp.sign_in_as(Person::new("g-5", "maker@example.com"));
    let access = access_of(rig, &sign_in(rig, "google").await).await.unwrap();
    let list = identities(rig, &access).await;
    assert_eq!(
        list["has_password"], false,
        "made by the provider: no password"
    );
    let id = list["providers"][0]["id"].as_i64().unwrap();
    (access, id)
}

#[tokio::test]
async fn the_last_way_to_sign_in_is_never_removed() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (access, id) = maker(&rig).await;
        let ticket = fresh_ticket(&rig, &access).await;
        assert!(!ticket.is_empty());
        let path = format!("/auth/identities/{id}/unlink");
        let last = post(&rig, &path, &access, json!({"ticket": ticket})).await;
        assert_eq!(last.status, 409, "{}", last.body);
        let after = identities(&rig, &access).await;
        assert_eq!(after["providers"].as_array().map(Vec::len), Some(1));
        let made_up = post(&rig, &path, &access, json!({"ticket": "made-up"})).await;
        assert_eq!(made_up.status, 403, "{}", made_up.body);
    })
    .await;
}

#[tokio::test]
async fn a_password_is_added_with_a_fresh_provider_sign_in_and_then_the_provider_can_go() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (access, id) = maker(&rig).await;
        let add = "/auth/password/add";
        let fake = post(
            &rig,
            add,
            &access,
            json!({"ticket": "made-up", "password": PASSWORD}),
        )
        .await;
        assert_eq!(fake.status, 403, "{}", fake.body);
        let weak = json!({"ticket": fresh_ticket(&rig, &access).await, "password": "short"});
        assert_eq!(post(&rig, add, &access, weak).await.status, 400);
        let ticket = fresh_ticket(&rig, &access).await;
        let body = json!({"ticket": ticket, "password": PASSWORD});
        let added = post(&rig, add, &access, body.clone()).await;
        assert_eq!(added.status, 204, "{}", added.body);
        assert_eq!(identities(&rig, &access).await["has_password"], true);
        assert_eq!(
            login(&rig.s, "maker@example.com", PASSWORD).await.status,
            200
        );
        let events = "SELECT count(*) FROM headla_activity WHERE action = 'password_added'";
        assert_eq!(count(&env, events).await, 1);
        // The ticket was used up; the account has a password now, so it cannot be added twice.
        assert_eq!(post(&rig, add, &access, body).await.status, 409);
        // With a password, the provider can go: the password is the way left.
        let gone = json!({"ticket": fresh_ticket(&rig, &access).await});
        let unlink = format!("/auth/identities/{id}/unlink");
        assert_eq!(post(&rig, &unlink, &access, gone).await.status, 204);
        assert_eq!(
            login(&rig.s, "maker@example.com", PASSWORD).await.status,
            200
        );
        assert_eq!(
            fresh_ticket(&rig, &access).await,
            "",
            "no provider left to prove it with"
        );
    })
    .await;
}

/// The id of the person behind `access`.
async fn id_of(rig: &Rig, access: &str) -> String {
    let me = send(&rig.s, "GET", "/users/me", Some(access), Value::Null).await;
    me.body["data"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

async fn patch(rig: &Rig, id: &str, access: &str, body: Value) -> Answer {
    send(&rig.s, "PATCH", &format!("/users/{id}"), Some(access), body).await
}

/// Issue #508: the last active administrator keeps a way to sign in, and a second administrator's sign-in can change.
/// The refusals here come from the rule every account has (no account loses its last way to sign in, and a password is
/// never emptied), which already covers the last administrator: the count of administrators needs no sign-in clause.
/// Extends `the_last_way_to_sign_in_is_never_removed` above (the same person the provider made, with no password),
/// which stays about any account; here that person is made the last administrator first.
#[tokio::test]
async fn the_last_administrator_keeps_a_way_to_sign_in() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (access, id) = maker(&rig).await;
        let (made, first) = (id_of(&rig, &access).await, id_of(&rig, &rig.admin).await);
        let admin = json!({"roles": ["administrator"]});
        assert_eq!(
            patch(&rig, &made, &rig.admin, admin.clone()).await.status,
            200
        );
        // The role change ended their sessions (issue #574): they sign in with the provider again.
        assert_eq!(
            send(&rig.s, "GET", "/users/me", Some(&access), Value::Null)
                .await
                .status,
            401
        );
        let access = access_of(&rig, &sign_in(&rig, "google").await)
            .await
            .unwrap();
        // A password can never be emptied, for an administrator or anyone.
        let cleared = patch(&rig, &made, &rig.admin, json!({"password": ""})).await;
        assert_eq!(cleared.status, 400, "{}", cleared.body);
        // The first administrator steps down: the person who signs in with the provider is the last one.
        let down = patch(&rig, &first, &rig.admin, json!({"roles": ["editor"]})).await;
        assert_eq!(down.status, 200, "{}", down.body);
        let unlink = format!("/auth/identities/{id}/unlink");
        let gone = json!({"ticket": fresh_ticket(&rig, &access).await});
        let refused = post(&rig, &unlink, &access, gone).await;
        assert_eq!(refused.status, 409, "{}", refused.body);
        assert!(
            !fresh_ticket(&rig, &access).await.is_empty(),
            "the provider still signs them in"
        );
        // With a second administrator again and a password of their own, the provider can go.
        assert_eq!(patch(&rig, &first, &access, admin).await.status, 200);
        let body = json!({"ticket": fresh_ticket(&rig, &access).await, "password": PASSWORD});
        assert_eq!(
            post(&rig, "/auth/password/add", &access, body).await.status,
            204
        );
        let gone = json!({"ticket": fresh_ticket(&rig, &access).await});
        assert_eq!(post(&rig, &unlink, &access, gone).await.status, 204);
        assert_eq!(
            login(&rig.s, "maker@example.com", PASSWORD).await.status,
            200
        );
    })
    .await;
}
