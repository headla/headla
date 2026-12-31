//! The list of sessions through the real router and PostgreSQL: people list and end their own
//! sessions, administrators those of anyone, and nobody else's.

mod common;

use common::{call, code, me, refresh, send, sign_in, CHROME, FIREFOX};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The proof of who is asking that ending one's own sessions needs.
fn own() -> Value {
    json!({"password": EDITOR_PW})
}

/// The id of the user behind `access`.
async fn id_of(s: &common::Services, access: &str) -> String {
    let who = me(s, access).await;
    who.body["data"]["id"].as_str().unwrap_or("").to_string()
}

/// The editor signed in twice (Firefox, then Chrome), and the id of the first session as the second one lists it.
async fn two_sessions(
    env: &headla_testkit::Env,
) -> (common::Services, common::Signed, common::Signed, String) {
    let s = Arc::new(env.offline_services());
    let first = sign_in(&s, "editor@example.com", EDITOR_PW, FIREFOX).await;
    let second = sign_in(&s, "editor@example.com", EDITOR_PW, CHROME).await;
    let list = call(&s, "GET", "/auth/sessions", &second.access).await;
    let rows = list.body["data"].as_array().cloned().unwrap_or_default();
    let other = rows.iter().find(|r| r["current"] == false);
    let other = other.and_then(|r| r["id"].as_str()).unwrap_or("");
    (s, first, second, other.to_string())
}

#[tokio::test]
async fn the_list_names_the_devices_and_marks_this_one() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        sign_in(&s, "editor@example.com", EDITOR_PW, FIREFOX).await;
        let second = sign_in(&s, "editor@example.com", EDITOR_PW, CHROME).await;
        let list = call(&s, "GET", "/auth/sessions", &second.access).await;
        assert_eq!(list.status, 200, "{}", list.body);
        let rows = list.body["data"].as_array().cloned().unwrap_or_default();
        assert_eq!(rows.len(), 2);
        let devices: Vec<&str> = rows.iter().filter_map(|r| r["device"].as_str()).collect();
        assert!(devices.contains(&"Firefox on Linux") && devices.contains(&"Chrome on macOS"));
        let current: Vec<&Value> = rows.iter().filter(|r| r["current"] == true).collect();
        assert_eq!(current.len(), 1);
        assert_eq!(current[0]["device"], "Chrome on macOS");
        assert!(
            !list.body.to_string().contains("token"),
            "no secrets in the list"
        );
    })
    .await;
}

#[tokio::test]
async fn signing_one_session_out_stops_its_tokens_at_once() {
    with_env(true, |env| async move {
        let (s, first, second, other) = two_sessions(&env).await;
        let path = format!("/auth/sessions/{other}");
        let ended = send(&s, "DELETE", &path, Some(&second.access), own()).await;
        assert_eq!(ended.status, 204, "{}", ended.body);
        assert_eq!(me(&s, &first.access).await.status, 401);
        assert_eq!(refresh(&s, &first.refresh).await.status, 401);
        let missing = send(&s, "DELETE", &path, Some(&second.access), own()).await;
        assert_eq!(
            (missing.status, code(&missing)),
            (404, json!("RESOURCE_NOT_FOUND"))
        );
        assert_eq!(me(&s, &second.access).await.status, 200);
    })
    .await;
}

#[tokio::test]
async fn signing_out_everywhere_ends_this_session_too() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let first = sign_in(&s, "editor@example.com", EDITOR_PW, FIREFOX).await;
        let second = sign_in(&s, "editor@example.com", EDITOR_PW, CHROME).await;
        // A missing or wrong password on the count path is refused and ends nothing.
        for body in [Value::Null, json!({"password": "wrong password 1"})] {
            let path = "/auth/sessions?return=count";
            let a = send(&s, "DELETE", path, Some(&second.access), body).await;
            assert_eq!(
                (a.status, a.body["errors"][0]["field"].clone()),
                (400, json!("password")),
                "{}",
                a.body
            );
        }
        assert_eq!(me(&s, &first.access).await.status, 200, "nothing was ended");
        let all = send(
            &s,
            "DELETE",
            "/auth/sessions?return=count",
            Some(&second.access),
            own(),
        )
        .await;
        assert_eq!(all.status, 200, "{}", all.body);
        // The answer says how many sessions the server ended, not how many the page listed.
        assert_eq!(all.body["data"]["ended"], 2, "{}", all.body);
        assert_eq!(me(&s, &second.access).await.status, 401);
        assert_eq!(me(&s, &first.access).await.status, 401);
    })
    .await;
}

#[tokio::test]
async fn others_may_not_see_or_end_a_persons_sessions() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let author = sign_in(&s, "author@example.com", AUTHOR_PW, CHROME).await;
        let editor = sign_in(&s, "editor@example.com", EDITOR_PW, FIREFOX).await;
        let id = id_of(&s, &author.access).await;
        let path = format!("/users/{id}/sessions");
        let own = call(&s, "GET", &path, &author.access).await;
        assert_eq!(
            own.status, 200,
            "a person lists their own sessions here too"
        );
        let nosy = call(&s, "GET", &path, &editor.access).await;
        assert_eq!(
            (nosy.status, code(&nosy)),
            (403, json!("PERMISSION_DENIED"))
        );
        assert_eq!(call(&s, "DELETE", &path, &editor.access).await.status, 403);
        assert_eq!(me(&s, &author.access).await.status, 200);
    })
    .await;
}

#[tokio::test]
async fn an_administrator_sees_and_ends_the_sessions_of_a_person() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let author = sign_in(&s, "author@example.com", AUTHOR_PW, CHROME).await;
        let id = id_of(&s, &author.access).await;
        let list = call(&s, "GET", &format!("/users/{id}/sessions"), &admin.access).await;
        assert_eq!(list.status, 200, "{}", list.body);
        let rows = list.body["data"].as_array().cloned().unwrap_or_default();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0]["current"], false,
            "not marked on someone else's list"
        );
        let sid = rows[0]["id"].as_str().unwrap_or("").to_string();
        let gone = format!("/users/{id}/sessions/{sid}");
        assert_eq!(call(&s, "DELETE", &gone, &admin.access).await.status, 204);
        assert_eq!(me(&s, &author.access).await.status, 401);
        assert_eq!(me(&s, &admin.access).await.status, 200);
        // Ending every session of a person: 204 with no body, as it was, or with `?return=count` how many ended.
        let all = format!("/users/{id}/sessions");
        let again = sign_in(&s, "author@example.com", AUTHOR_PW, CHROME).await;
        assert_eq!(call(&s, "DELETE", &all, &admin.access).await.status, 204);
        assert_eq!(me(&s, &again.access).await.status, 401);
        let again = sign_in(&s, "author@example.com", AUTHOR_PW, CHROME).await;
        let all = call(&s, "DELETE", &format!("{all}?return=count"), &admin.access).await;
        assert_eq!(
            (all.status, all.body["data"]["ended"].clone()),
            (200, json!(1)),
            "{}",
            all.body
        );
        assert_eq!(me(&s, &again.access).await.status, 401);
    })
    .await;
}

#[tokio::test]
async fn ending_your_own_sessions_asks_for_the_password_or_a_code_again() {
    // OWASP ASVS 5.0.0 V7.5.2: "having authenticated again with at least one factor".
    with_env(true, |env| async move {
        let (s, first, second, other) = two_sessions(&env).await;
        let one = format!("/auth/sessions/{other}");
        let access = Some(second.access.as_str());
        for (what, body) in [
            ("no proof", Value::Null),
            ("an empty one", json!({})),
            ("a wrong password", json!({"password": "wrong password 1"})),
            ("a code without two-factor", json!({"code": "123456"})),
        ] {
            let a = send(&s, "DELETE", &one, access, body.clone()).await;
            assert_eq!(
                (a.status, a.body["errors"][0]["field"].clone()),
                (400, json!("password")),
                "{what}: {}",
                a.body
            );
        }
        // Every wrong answer counts against the rate limit like a wrong password at sign-in: after these four, the right
        // proof takes the last free attempt (issue #749).
        assert_eq!(me(&s, &first.access).await.status, 200, "nothing was ended");
        assert_eq!(send(&s, "DELETE", &one, access, own()).await.status, 204);
        assert_eq!(me(&s, &first.access).await.status, 401);
        let all = send(&s, "DELETE", "/auth/sessions", access, Value::Null).await;
        assert_eq!(all.status, 400);
        assert_eq!(
            me(&s, &second.access).await.status,
            200,
            "nothing more was ended"
        );
    })
    .await;
}
