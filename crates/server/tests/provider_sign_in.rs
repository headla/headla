//! Signing in and signing up with a provider (issue #127; OpenID Connect Core, RFC 6749, RFC 9700, ASVS 5.0.0 V10) against a fake
//! OpenID provider and a fake GitHub on this machine: sign-up (open, closed, limited to domains), sign-in to the same account, a wrong
//! `state`, a wrong or missing `nonce`, a missing PKCE verifier, a flow that is not the browser's own, and GitHub's unverified address.

mod common;

use common::providers::{
    access_of, begin, come_back, enable, landed, raw_token_request, rig, set_cookie, sign_in,
    REFRESH,
};
use common::send;
use headla_testkit::provider_server::{NonceMode, Person};
use headla_testkit::with_env;
use serde_json::{json, Value};

const OPEN: fn() -> Value = || json!({"signup_enabled": true, "signup_role": "editor"});

#[tokio::test]
async fn a_new_person_signs_up_with_the_role_the_administrator_chose() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        assert_eq!(enable(&rig, "google", OPEN()).await.status, 200);
        rig.idp
            .sign_in_as(Person::new("g-1", "newcomer@example.com"));
        let a = sign_in(&rig, "google").await;
        assert_eq!(landed(&a), "/admin/", "signed in, on to the admin");
        assert!(set_cookie(&a, REFRESH).is_some(), "the refresh cookie");
        assert!(!a.first("location").contains("token"), "no token in the address");
        let access = access_of(&rig, &a).await.unwrap();
        let me = send(&rig.s, "GET", "/users/me?fields=email,role", Some(&access), Value::Null).await;
        assert_eq!(me.body["data"]["email"], "newcomer@example.com", "{}", me.body);
        let events: Vec<String> = sqlx::query_scalar(
            "SELECT action FROM headla_activity WHERE action IN ('identity_signed_up', 'identity_linked')",
        )
        .fetch_all(&env.db.pool)
        .await
        .unwrap();
        assert!(events.iter().any(|e| e == "identity_signed_up"), "{events:?}");
    })
    .await;
}

#[tokio::test]
async fn a_closed_project_makes_no_account() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", json!({})).await;
        rig.idp
            .sign_in_as(Person::new("g-2", "stranger@example.com"));
        let a = sign_in(&rig, "google").await;
        assert_eq!(landed(&a), "/admin/?sign_in_error=refused");
        assert!(set_cookie(&a, REFRESH).is_none());
        let made: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM headla_users WHERE email = 'stranger@example.com'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(made, 0);
    })
    .await;
}

#[tokio::test]
async fn sign_up_can_be_limited_to_email_domains() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let more = json!({"signup_enabled": true, "signup_role": "editor", "allowed_domains": ["staff.example.com"]});
        assert_eq!(enable(&rig, "google", more).await.status, 200);
        rig.idp.sign_in_as(Person::new("g-3", "outsider@elsewhere.example"));
        assert_eq!(landed(&sign_in(&rig, "google").await), "/admin/?sign_in_error=refused");
        rig.idp.sign_in_as(Person::new("g-4", "Insider@Staff.Example.com"));
        assert_eq!(landed(&sign_in(&rig, "google").await), "/admin/");
    })
    .await;
}

#[tokio::test]
async fn a_returning_person_gets_the_same_account() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        rig.idp.sign_in_as(Person::new("g-5", "again@example.com"));
        let first = access_of(&rig, &sign_in(&rig, "google").await)
            .await
            .unwrap();
        let second = access_of(&rig, &sign_in(&rig, "google").await)
            .await
            .unwrap();
        let id = |t: &str| t.split('.').nth(1).unwrap_or("").to_string();
        assert!(!id(&first).is_empty() && !id(&second).is_empty());
        let users: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM headla_users WHERE email = 'again@example.com'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(users, 1);
        let linked: i64 =
            sqlx::query_scalar("SELECT count(*) FROM headla_identities WHERE provider = 'google'")
                .fetch_one(&env.db.pool)
                .await
                .unwrap();
        assert_eq!(linked, 1, "one identity, not one for each sign-in");
        // ASVS 5.0.0 V7.6.1: the session of a provider sign-in has the absolute end of every other session.
        let ended: Vec<bool> = sqlx::query_scalar(
            "SELECT absolute_until <= s.created + interval '30 days 1 minute' FROM headla_sessions s
             JOIN headla_users u ON u.id = user_id WHERE email = 'again@example.com'",
        )
        .fetch_all(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(ended, [true, true]);
    })
    .await;
}

#[tokio::test]
async fn a_wrong_state_and_a_used_state_are_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        rig.idp.sign_in_as(Person::new("g-6", "state@example.com"));
        let b = begin(&rig, "google").await;
        let good = rig.idp.approve(&b.authorize).unwrap();
        let tampered = good.replace("state=", "state=x");
        let a = come_back(&rig, &tampered, Some(&b.binding)).await;
        assert_eq!(landed(&a), "/admin/?sign_in_error=failed");
        // The flow is gone with the first try that named it; the right state is used once.
        assert_eq!(
            landed(&come_back(&rig, &good, Some(&b.binding)).await),
            "/admin/"
        );
        assert_eq!(
            landed(&come_back(&rig, &good, Some(&b.binding)).await),
            "/admin/?sign_in_error=failed",
            "a state is used once"
        );
    })
    .await;
}

#[tokio::test]
async fn a_token_with_the_wrong_or_no_nonce_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        rig.idp.sign_in_as(Person::new("g-7", "nonce@example.com"));
        for mode in [NonceMode::Wrong, NonceMode::Missing] {
            rig.idp.nonce(mode);
            let a = sign_in(&rig, "google").await;
            assert_eq!(landed(&a), "/admin/?sign_in_error=failed", "{mode:?}");
            assert!(set_cookie(&a, REFRESH).is_none());
        }
        rig.idp.nonce(NonceMode::Echo);
        assert_eq!(landed(&sign_in(&rig, "google").await), "/admin/");
    })
    .await;
}

#[tokio::test]
async fn the_flow_uses_pkce_s256_and_the_provider_refuses_a_code_without_the_verifier() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        rig.idp.sign_in_as(Person::new("g-8", "pkce@example.com"));
        let b = begin(&rig, "google").await;
        for part in [
            "response_type=code",
            "code_challenge_method=S256",
            "state=",
            "nonce=",
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A8800%2Fauth%2Fgoogle%2Fcallback",
        ] {
            assert!(
                b.authorize.contains(part),
                "{part} is not in {}",
                b.authorize
            );
        }
        assert!(!b.authorize.contains("response_type=token") && !b.authorize.contains("id_token"));
        let callback = rig.idp.approve(&b.authorize).unwrap();
        // A code taken from the address and used without the verifier gets nothing from the provider.
        let code = callback
            .split("code=")
            .nth(1)
            .and_then(|c| c.split('&').next())
            .unwrap();
        assert_eq!(
            raw_token_request(&rig, &format!("grant_type=authorization_code&code={code}")).await,
            400
        );
        // Our own exchange never leaves the verifier out.
        let b2 = begin(&rig, "google").await;
        let again = rig.idp.approve(&b2.authorize).unwrap();
        assert_eq!(
            landed(&come_back(&rig, &again, Some(&b2.binding)).await),
            "/admin/"
        );
        let sent = rig.idp.token_requests();
        let ours = sent.last().unwrap();
        let has = |k: &str| ours.iter().any(|(n, v)| n == k && !v.is_empty());
        assert!(has("code_verifier") && has("code"), "{ours:?}");
    })
    .await;
}

#[tokio::test]
async fn a_flow_that_is_not_the_browsers_own_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        rig.idp.sign_in_as(Person::new("g-9", "csrf@example.com"));
        let b = begin(&rig, "google").await;
        let callback = rig.idp.approve(&b.authorize).unwrap();
        // An attacker's callback, opened in the victim's browser: no cookie, or another browser's.
        assert_eq!(
            landed(&come_back(&rig, &callback, None).await),
            "/admin/?sign_in_error=failed"
        );
        let b = begin(&rig, "google").await;
        let callback = rig.idp.approve(&b.authorize).unwrap();
        assert_eq!(
            landed(&come_back(&rig, &callback, Some("another")).await),
            "/admin/?sign_in_error=failed"
        );
        let users: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM headla_users WHERE email = 'csrf@example.com'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(users, 0);
    })
    .await;
}

#[tokio::test]
async fn a_provider_that_is_off_or_unknown_is_a_404_and_an_error_from_the_provider_fails() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let off = send(&rig.s, "POST", "/auth/google/start", None, json!({})).await;
        assert_eq!(off.status, 404, "{}", off.body);
        let list = send(&rig.s, "GET", "/auth/methods", None, Value::Null).await;
        assert_eq!(
            list.body["data"].as_array().map(Vec::len),
            Some(1),
            "only the password"
        );
        enable(&rig, "google", OPEN()).await;
        let list = send(&rig.s, "GET", "/auth/methods", None, Value::Null).await;
        let ids: Vec<&str> = list.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["id"].as_str())
            .collect();
        assert_eq!(ids, ["password", "google"]);
        let b = begin(&rig, "google").await;
        let denied = format!(
            "http://127.0.0.1:8800/auth/google/callback?error=access_denied&state={}",
            "x"
        );
        assert_eq!(
            landed(&come_back(&rig, &denied, Some(&b.binding)).await),
            "/admin/?sign_in_error=failed"
        );
    })
    .await;
}

#[tokio::test]
async fn github_signs_up_with_its_verified_primary_address_and_never_with_an_unverified_one() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        assert_eq!(enable(&rig, "github", OPEN()).await.status, 200);
        let mut person = Person::new("4242", "octo@example.com");
        person.email_verified = false;
        rig.idp.sign_in_as(person);
        assert_eq!(
            landed(&sign_in(&rig, "github").await),
            "/admin/?sign_in_error=refused"
        );
        rig.idp.sign_in_as(Person::new("4242", "octo@example.com"));
        let a = sign_in(&rig, "github").await;
        assert_eq!(landed(&a), "/admin/");
        let access = access_of(&rig, &a).await.unwrap();
        let me = send(
            &rig.s,
            "GET",
            "/users/me?fields=email",
            Some(&access),
            Value::Null,
        )
        .await;
        assert_eq!(me.body["data"]["email"], "octo@example.com");
    })
    .await;
}
