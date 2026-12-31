//! The address list of a role, through the real router and PostgreSQL (issue #1173): a person or an API token whose role has a list
//! is refused from an address outside it, at every request, at sign-in and at a renewal. The tests plant the list with SQL, because
//! the API refuses some of them (issue #1272, `crates/api/tests/role_address_lists.rs`).
//!
//! New file: the closest tests are `the_person_is_limited_to_the_setup_until_it_is_done` (`two_factor_roles.rs`, another setting of
//! a role that limits its people) and `a_403_is_logged_with_the_actor_the_route_and_the_client_and_no_token`
//! (`security_events.rs`). Neither sends the same request from two addresses, which every case here needs.

mod common;

use common::api::{as_admin, as_admin_and_author, ok};
use common::capture::capture;
use common::providers::{
    count, enable, landed, link_editor, rig, set_cookie, sign_in, verify, REFRESH,
};
use common::{edge, send_via, Answer, Services, Via};
use headla_testkit::provider_server::Person;
use headla_testkit::{with_env, Env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};

const INSIDE: &str = "203.0.113.7:4000";
const OUTSIDE: &str = "198.51.100.7:4000";
const PROXY: &str = "10.0.0.7:4000";
const OFFICE: &str = "203.0.113.0/24";

/// One request from the address `peer`.
async fn call(
    s: &Services,
    peer: &'static str,
    route: (&str, &str),
    token: Option<&str>,
    body: Value,
) -> Answer {
    let via = Via {
        edge: None,
        peer: Some(peer),
    };
    send_via(s, &via, route, (token, body), &[]).await
}

/// The status of a read of the articles with `token` from `peer`.
async fn read(s: &Services, peer: &'static str, token: &str) -> u16 {
    let route = ("GET", "/items/articles");
    call(s, peer, route, Some(token), Value::Null).await.status
}

/// The 403 of a role that may not be used from here: it names no network.
fn assert_refused(a: &Answer) {
    assert_eq!(a.status, 403, "{}", a.body);
    assert_eq!(a.body["code"], "PERMISSION_DENIED");
    assert_eq!(
        a.body["detail"],
        "Your role can't be used from this address."
    );
    assert!(!a.body.to_string().contains("203.0.113"), "{}", a.body);
}

async fn sessions_of(env: &Env, email: &str) -> i64 {
    let sql = "SELECT count(*) FROM headla_sessions s JOIN headla_users u ON u.id = s.user_id WHERE u.email = $1";
    sqlx::query_scalar(sql)
        .bind(email)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_request_from_outside_is_403_and_a_security_event_is_recorded() {
    with_env(true, |env| async move {
        let (s, _, author) = as_admin_and_author(&env).await;
        assert_eq!(read(&s, OUTSIDE, &author).await, 200, "before the list");
        env.limit_role("author", OFFICE).await.unwrap();
        // A refused request is no use of the session (issue #1255): the time of its last use stays.
        let old = "UPDATE headla_sessions SET last_active = now() - interval '5 minutes'";
        sqlx::query(old).execute(&env.db.pool).await.unwrap();
        let idle =
            "SELECT count(*) FROM headla_sessions WHERE last_active < now() - interval '4 minutes'";
        let before = count(&env, idle).await;
        assert_eq!(read(&s, OUTSIDE, &author).await, 403);
        assert_eq!(count(&env, idle).await, before, "refused");
        let (sink, _guard) = capture().await;
        assert_eq!(read(&s, INSIDE, &author).await, 200);
        assert_eq!(count(&env, idle).await, before - 1, "let in");
        assert_eq!(sink.events(), Vec::<String>::new());
        let route = ("GET", "/items/articles");
        assert_refused(&call(&s, OUTSIDE, route, Some(&author), Value::Null).await);
        let events = sink.events();
        assert_eq!(events.len(), 1, "{events:?}");
        for want in [
            "event=authz_fail",
            "client=198.51.100.7",
            "path=/items/articles",
            "status=403",
        ] {
            assert!(events[0].contains(want), "{want} missing in {}", events[0]);
        }
        assert!(!sink.text().contains(OFFICE), "the list is not written");
        // Behind a trusted proxy the address is the one it reports; from anyone else the header changes nothing.
        let behind = edge::edge(&s, "10.0.0.0/8", (0, 0), 6_000);
        // Nor does a `Forwarded` of the client, which the proxy passes on (issue #1858).
        for (peer, client, forged, status) in [
            (PROXY, "203.0.113.7", "for=198.51.100.7", 200),
            (PROXY, "198.51.100.7", "for=203.0.113.7", 403),
            (OUTSIDE, "203.0.113.7", "for=203.0.113.7", 403),
        ] {
            let headers = [("x-forwarded-for", client), ("forwarded", forged)];
            let via = edge::via(&behind, peer);
            let a = send_via(&s, &via, route, (Some(&author), Value::Null), &headers).await;
            assert_eq!(a.status, status, "{peer} for {client}: {}", a.body);
        }
    })
    .await;
}

#[tokio::test]
async fn an_api_token_of_the_role_is_refused_from_outside() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let secret = |made: Value| made["secret"].as_str().unwrap_or_default().to_string();
        let body = |role: &str| json!({"name": role, "role": role});
        let author = secret(ok(&s, "POST", "/tokens", &admin, body("author")).await);
        let editor = secret(ok(&s, "POST", "/tokens", &admin, body("editor")).await);
        env.limit_role("author", OFFICE).await.unwrap();
        // Only a call that was let in is a use of the token (issue #1255).
        let used = "SELECT count(*) FROM headla_api_tokens WHERE last_used IS NOT NULL";
        assert_eq!(read(&s, OUTSIDE, &author).await, 403);
        assert_eq!(count(&env, used).await, 0);
        assert_eq!(read(&s, INSIDE, &author).await, 200);
        assert_eq!(count(&env, used).await, 1);
        assert_eq!(read(&s, OUTSIDE, &editor).await, 200, "another role");
    })
    .await;
}

#[tokio::test]
async fn sign_in_from_outside_is_refused_and_no_session_is_made() {
    with_env(true, |env| async move {
        let (s, _) = as_admin(&env).await;
        env.limit_role("author", OFFICE).await.unwrap();
        let login = |peer, password: &str| {
            let body = json!({"email": "author@example.com", "password": password});
            let s = s.clone();
            async move { call(&s, peer, ("POST", "/auth/login"), None, body).await }
        };
        assert_refused(&login(OUTSIDE, AUTHOR_PW).await);
        assert_eq!(sessions_of(&env, "author@example.com").await, 0);
        // Who cannot prove who they are learns nothing about the role.
        let wrong = login(OUTSIDE, "not the password").await;
        assert_eq!(
            (wrong.status, &wrong.body["code"]),
            (401, &json!("INVALID_CREDENTIALS"))
        );
        assert_eq!(login(INSIDE, AUTHOR_PW).await.status, 200);
        assert_eq!(sessions_of(&env, "author@example.com").await, 1);
    })
    .await;
}

/// A provider sends the browser back with a redirect, not with an answer of the API: the refusal is the same security event.
#[tokio::test]
async fn a_provider_sign_in_from_an_address_that_is_not_known_is_refused_and_recorded() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", json!({})).await;
        link_editor(&rig, "google", "g-1").await;
        env.limit_role("editor", OFFICE).await.unwrap();
        let before = sessions_of(&env, "editor@example.com").await;
        // What a sign-in leaves behind: accounts, linked identities, their uses and the entries of a link.
        let traces = "SELECT (SELECT count(*) FROM headla_users)
            + (SELECT count(*) + count(last_used) FROM headla_identities)
            + (SELECT count(*) FROM headla_activity WHERE action = 'identity_linked')";
        let left = count(&env, traces).await;
        let (sink, _guard) = capture().await;
        let back = sign_in(&rig, "google").await;
        assert_eq!(landed(&back), "/admin/?sign_in_error=refused");
        assert_eq!(set_cookie(&back, REFRESH), None);
        assert_eq!(sessions_of(&env, "editor@example.com").await, before);
        let events = sink.events();
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(events[0].contains("event=authz_fail"), "{}", events[0]);
        // A new person whose sign-up role has the list is refused the same way, and no account is made for them (issue #1255).
        let open = json!({"signup_enabled": true, "signup_role": "editor"});
        assert_eq!(enable(&rig, "google", open).await.status, 200);
        rig.idp.sign_in_as(Person::new("g-2", "new@example.com"));
        let back = sign_in(&rig, "google").await;
        assert_eq!(landed(&back), "/admin/?sign_in_error=refused");
        // So is the editor with an account of the provider that their verified address would link.
        verify(&env, "editor@example.com").await;
        rig.idp.sign_in_as(Person::new("g-3", "editor@example.com"));
        let back = sign_in(&rig, "google").await;
        assert_eq!(landed(&back), "/admin/?sign_in_error=refused");
        assert_eq!(count(&env, traces).await, left);
        assert_eq!(sink.events().len(), 3, "{:?}", sink.events());
        // A person whose role may not use the admin is refused after the sign-in, and that is recorded too (issue #1251).
        let open =
            "UPDATE headla_roles SET ip_allow = '{}', admin_access = false WHERE key = 'editor'";
        sqlx::query(open).execute(&env.db.pool).await.unwrap();
        rig.idp.sign_in_as(Person::new("g-1", "editor@example.com"));
        let back = sign_in(&rig, "google").await;
        assert_eq!(landed(&back), "/admin/?sign_in_error=no_admin");
        let events = sink.events();
        assert_eq!(events.len(), 4, "{events:?}");
        for want in ["event=authz_fail", "client=", "path=/auth/google/callback"] {
            assert!(events[3].contains(want), "{want} missing in {}", events[3]);
        }
    })
    .await;
}

#[tokio::test]
async fn refresh_from_outside_is_refused() {
    with_env(true, |env| async move {
        let (s, _) = as_admin(&env).await;
        let signed = common::sign_in(&s, "author@example.com", AUTHOR_PW, common::CHROME).await;
        env.limit_role("author", OFFICE).await.unwrap();
        let refresh = |peer| {
            let (s, body) = (s.clone(), json!({"refresh_token": signed.refresh}));
            async move { call(&s, peer, ("POST", "/auth/refresh"), None, body).await }
        };
        assert_refused(&refresh(OUTSIDE).await);
        // The refusal used nothing up: the same token renews from the office.
        let inside = refresh(INSIDE).await;
        assert_eq!(inside.status, 200, "{}", inside.body);
    })
    .await;
}

#[tokio::test]
async fn an_administrator_with_a_list_is_refused_from_outside() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        env.limit_role("administrator", OFFICE).await.unwrap();
        let route = ("GET", "/users");
        assert_refused(&call(&s, OUTSIDE, route, Some(&admin), Value::Null).await);
        let inside = call(&s, INSIDE, route, Some(&admin), Value::Null).await;
        assert_eq!(inside.status, 200, "{}", inside.body);
        let body = json!({"email": "admin@example.com", "password": ADMIN_PW});
        assert_refused(&call(&s, OUTSIDE, ("POST", "/auth/login"), None, body).await);
        // Locked out: the statement of docs/security/sessions-and-authorization.md opens the role again.
        let doc = include_str!("../../../docs/security/sessions-and-authorization.md");
        let clear = "UPDATE headla_roles SET ip_allow = '{}' WHERE key = 'administrator';";
        assert!(doc.contains(clear), "the documented statement");
        sqlx::query(clear).execute(&env.db.pool).await.unwrap();
        let again = call(&s, OUTSIDE, route, Some(&admin), Value::Null).await;
        assert_eq!(again.status, 200, "{}", again.body);
    })
    .await;
}

#[tokio::test]
async fn members_of_other_roles_are_not_affected() {
    with_env(true, |env| async move {
        let (s, admin, author) = as_admin_and_author(&env).await;
        // The lists of the public role and the signed-in role are ignored.
        for role in ["editor", "anon", "authenticated"] {
            env.limit_role(role, OFFICE).await.unwrap();
        }
        assert_eq!(read(&s, OUTSIDE, &author).await, 200);
        assert_eq!(read(&s, OUTSIDE, &admin).await, 200);
        // Until the author's role is based on one with a list (issue #1197).
        env.base_role("author", "editor").await.unwrap();
        assert_eq!(read(&s, OUTSIDE, &author).await, 403);
        assert_eq!(read(&s, INSIDE, &author).await, 200);
        let route = ("GET", "/items/articles");
        let visitor = call(&s, OUTSIDE, route, None, Value::Null).await;
        assert_eq!(visitor.status, 200, "{}", visitor.body);
    })
    .await;
}
