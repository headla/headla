//! A saved change of the caller's own roles or password is reported as saved even when renewing the caller's session fails
//! (#748): the answer carries the change and `session: "ended"`, never an error. A role delete whose policy rebuild fails
//! still gives the caller fresh tokens. The closest tests are `a_person_who_changes_their_own_roles_gets_new_tokens_in_the_answer`
//! in sessions.rs and `an_administrator_who_deletes_a_role_they_hold_gets_fresh_tokens_and_their_other_sessions_end` in
//! session_renewal.rs: they set up the same changes, but over the plain repositories, and both files are near the 300-line
//! limit; these need a session store that refuses the renewal, or a broken policy rebuild, so they live here.

mod common;

use common::broken_schema::BrokenSchema;
use common::cookies::{cookie_of, post, HTTPS, NAME, SAME_ORIGIN};
use common::stuck_sessions::{services_over, StuckSessions};
use common::{me, refresh, send, send_with, sign_in, Services, FIREFOX};
use headla_testkit::{with_env, ADMIN_PW, PUBLIC_URL};
use serde_json::{json, Value};
use std::sync::Arc;

/// The id of the person signed in with `access`.
async fn id_of(s: &Services, access: &str) -> String {
    let who = me(s, access).await.body["data"]["id"].clone();
    who.as_str().unwrap_or("").to_string()
}

/// The repositories of `env` over a session store whose renewals can be made to find no row, and its switch.
fn stuck_repos(env: &headla_testkit::Env) -> (Arc<StuckSessions>, headla_db::Repositories) {
    let stuck = StuckSessions::over(env.repos.sessions.clone());
    let mut repos = env.repos.clone();
    repos.sessions = stuck.clone();
    (stuck, repos)
}

/// The services over a session store whose next renewal of a session finds no row, and the administrator signed in before.
async fn signed_in_and_stuck(env: &headla_testkit::Env) -> (Services, common::Signed) {
    let (stuck, repos) = stuck_repos(env);
    let s: Services = Arc::new(services_over(env, repos, PUBLIC_URL));
    let mine = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
    stuck.stick();
    (s, mine)
}

#[tokio::test]
async fn an_own_role_change_whose_renewal_fails_answers_with_the_saved_user_and_an_ended_session() {
    with_env(true, |env| async move {
        let (s, mine) = signed_in_and_stuck(&env).await;
        let roles = json!({"roles": ["administrator", "editor"]});
        let r = send(&s, "PATCH", "/users/me", Some(&mine.access), roles).await;
        assert_eq!(r.status, 200, "a saved change is not an error: {}", r.body);
        assert_eq!(r.body["data"]["session"], json!("ended"), "{}", r.body);
        let saved = r.body["data"]["roles"].as_array().map(Vec::len);
        assert_eq!(saved, Some(2), "the answer is the changed user: {}", r.body);
        assert_eq!(me(&s, &mine.access).await.status, 401, "the session ended");
        assert_eq!(refresh(&s, &mine.refresh).await.status, 401);
    })
    .await;
}

#[tokio::test]
async fn a_password_change_whose_renewal_fails_answers_saved_with_an_ended_session() {
    with_env(true, |env| async move {
        let (s, mine) = signed_in_and_stuck(&env).await;
        let new = "a different one 42 for #748";
        let body = json!({"current_password": ADMIN_PW, "new_password": new});
        let r = send(
            &s,
            "POST",
            "/auth/password/change",
            Some(&mine.access),
            body,
        )
        .await;
        assert_eq!(r.status, 200, "a saved change is not an error: {}", r.body);
        assert_eq!(r.body["data"], json!({"session": "ended"}), "{}", r.body);
        assert_eq!(refresh(&s, &mine.refresh).await.status, 401);
        let login = json!({"email": "admin@example.com", "password": new});
        let again = send(&s, "POST", "/auth/login", None, login).await;
        assert_eq!(
            again.status, 200,
            "the new password was saved: {}",
            again.body
        );
    })
    .await;
}

#[tokio::test]
async fn an_own_role_change_from_a_browser_sends_the_new_refresh_token_only_in_the_cookie() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services_at(HTTPS));
        let login = json!({"email": "admin@example.com", "password": ADMIN_PW, "session": "cookie", "remember": true});
        let a = send_with(&s, "POST", "/auth/login", None, login, &SAME_ORIGIN).await;
        let (access, old) = (a.body["data"]["access_token"].as_str().unwrap_or("").to_string(), cookie_of(&a).unwrap_or_default());
        let jar = format!("{NAME}={old}");
        let mut headers = SAME_ORIGIN.to_vec();
        headers.push(("cookie", &jar));
        let path = format!("/users/{}", id_of(&s, &access).await);
        let roles = json!({"roles": ["administrator", "editor"]});
        let r = send_with(&s, "PATCH", &path, Some(&access), roles, &headers).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let session = &r.body["data"]["session"];
        assert!(session["access_token"].is_string(), "{}", r.body);
        assert!(session.get("refresh_token").is_none(), "no refresh token in the body: {}", r.body);
        let new = cookie_of(&r).unwrap_or_default();
        assert!(!new.is_empty() && new != old, "a new cookie: {:?}", r.header("set-cookie"));
        let renewed = post(&s, "/auth/refresh", json!({}), Some(&old), true).await;
        assert_eq!(renewed.status, 401, "the old cookie stops renewing");
        let renewed = post(&s, "/auth/refresh", json!({}), Some(&new), true).await;
        assert_eq!(renewed.status, 200, "the new cookie renews: {}", renewed.body);
    })
    .await;
}

/// The administrator in a new role of their own, added through `PATCH /users/me`: (role id, new access token, new refresh token).
async fn admin_in_own_role(s: &Services) -> (String, String, String) {
    let this = sign_in(s, "admin@example.com", ADMIN_PW, FIREFOX).await;
    let made = json!({"name": "Staff 748"});
    let made = send(s, "POST", "/roles", Some(&this.access), made).await;
    let role = text_of(&made.body["data"], "id");
    let roles = json!({"roles": ["administrator", role]});
    let r = send(s, "PATCH", "/users/me", Some(&this.access), roles).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let session = &r.body["data"]["session"];
    (
        role,
        text_of(session, "access_token"),
        text_of(session, "refresh_token"),
    )
}

fn text_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

#[tokio::test]
async fn a_role_delete_whose_policy_rebuild_fails_still_gives_the_caller_fresh_tokens() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let (role, access, held) = admin_in_own_role(&s).await;
        let mut repos = env.repos.clone();
        repos.schema = Arc::new(BrokenSchema);
        let broken: Services = Arc::new(services_over(&env, repos, PUBLIC_URL));
        let path = format!("/roles/{role}");
        let r = send(&broken, "DELETE", &path, Some(&access), Value::Null).await;
        assert_eq!(r.status, 500, "the failed rebuild is reported: {}", r.body);
        let (fresh, renew) = (
            text_of(&r.body["session"], "access_token"),
            text_of(&r.body["session"], "refresh_token"),
        );
        assert!(
            !fresh.is_empty() && !renew.is_empty(),
            "fresh tokens with the problem: {}",
            r.body
        );
        assert_eq!(
            me(&s, &fresh).await.status,
            200,
            "the new access token works"
        );
        let renewed = refresh(&s, &renew).await;
        assert_eq!(renewed.status, 200, "the new refresh token renews");
        assert_eq!(refresh(&s, &held).await.status, 401, "the old one does not");
        let gone = send(&s, "GET", &path, Some(&fresh), Value::Null).await;
        assert_eq!(gone.status, 404, "the role is deleted");
    })
    .await;
}

/// `DELETE /roles/{role}` from a browser that sends the refresh cookie, over `s`, signed in with `access`.
async fn delete_role_from_browser(s: &Services, role: &str, access: &str) -> common::Answer {
    let jar = format!("{NAME}=old-refresh-748");
    let mut headers = SAME_ORIGIN.to_vec();
    headers.push(("cookie", &jar));
    let path = format!("/roles/{role}");
    send_with(s, "DELETE", &path, Some(access), Value::Null, &headers).await
}

/// The answer removes the refresh cookie and is never cached.
fn assert_cookie_removed(r: &common::Answer) {
    let cookies = r.header("set-cookie");
    let cleared = format!("{NAME}=;");
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with(&cleared) && c.contains("Max-Age=0")),
        "the cookie is removed: {cookies:?}"
    );
    let caching = r.header("cache-control");
    assert!(
        caching.iter().any(|v| v == "no-store"),
        "never cached: {caching:?}"
    );
}

#[tokio::test]
async fn a_role_delete_whose_renewal_fails_answers_saved_with_an_ended_session_and_no_cookie() {
    with_env(true, |env| async move {
        let (stuck, repos) = stuck_repos(&env);
        let s: Services = Arc::new(services_over(&env, repos, HTTPS));
        let (role, access, _) = admin_in_own_role(&s).await;
        stuck.stick();
        let r = delete_role_from_browser(&s, &role, &access).await;
        assert_eq!(r.status, 200, "a saved delete is not an error: {}", r.body);
        assert_eq!(r.body, json!({"data": {"session": "ended"}}), "{}", r.body);
        assert_cookie_removed(&r);
        assert_eq!(me(&s, &access).await.status, 401, "the session ended");
        let again = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let gone = send(
            &s,
            "GET",
            &format!("/roles/{role}"),
            Some(&again.access),
            Value::Null,
        )
        .await;
        assert_eq!(gone.status, 404, "the role is deleted: {}", gone.body);
    })
    .await;
}

#[tokio::test]
async fn a_role_delete_whose_rebuild_and_renewal_both_fail_reports_the_problem_with_an_ended_session(
) {
    with_env(true, |env| async move {
        let (stuck, mut repos) = stuck_repos(&env);
        let s: Services = Arc::new(services_over(&env, repos.clone(), HTTPS));
        let (role, access, _) = admin_in_own_role(&s).await;
        repos.schema = Arc::new(BrokenSchema);
        let broken: Services = Arc::new(services_over(&env, repos, HTTPS));
        stuck.stick();
        let r = delete_role_from_browser(&broken, &role, &access).await;
        assert_eq!(r.status, 500, "the failed rebuild is reported: {}", r.body);
        assert_eq!(r.body["session"], json!("ended"), "{}", r.body);
        assert_eq!(
            r.body["saved"],
            json!(true),
            "the delete is saved (#786): {}",
            r.body
        );
        assert_cookie_removed(&r);
        assert_eq!(me(&s, &access).await.status, 401, "the session ended");
    })
    .await;
}

// Issue #786. The closest test is `a_role_delete_whose_policy_rebuild_fails_still_gives_the_caller_fresh_tokens` above; it cannot
// be extended, because there the caller holds the role and gets a session: here they do not, so the answer has none.
#[tokio::test]
async fn a_delete_of_a_role_the_caller_does_not_hold_whose_rebuild_fails_says_it_was_saved() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let this = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let made = send(
            &s,
            "POST",
            "/roles",
            Some(&this.access),
            json!({"name": "Staff 786"}),
        )
        .await;
        let path = format!("/roles/{}", text_of(&made.body["data"], "id"));
        let mut repos = env.repos.clone();
        repos.schema = Arc::new(BrokenSchema);
        let broken: Services = Arc::new(services_over(&env, repos, PUBLIC_URL));
        let r = send(&broken, "DELETE", &path, Some(&this.access), Value::Null).await;
        assert_eq!(r.status, 500, "the failed rebuild is reported: {}", r.body);
        assert_eq!(
            r.body["saved"],
            json!(true),
            "the delete is saved: {}",
            r.body
        );
        assert!(r.body.get("session").is_none(), "{}", r.body);
        assert_eq!(
            me(&s, &this.access).await.status,
            200,
            "the session goes on"
        );
        let gone = send(&s, "GET", &path, Some(&this.access), Value::Null).await;
        assert_eq!(gone.status, 404, "the role is deleted: {}", gone.body);
    })
    .await;
}
