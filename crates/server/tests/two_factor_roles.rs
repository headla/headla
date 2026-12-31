//! A role that requires two-factor sign-in, through the real router and PostgreSQL: the person
//! is limited to the setup until it is done, and cannot turn it off afterwards.

mod common;

use common::api::{as_admin_and_author, as_admin_and_editor};
use common::{call, code, next_code, send, token, turn_on, Services};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The administrator requires two-factor sign-in for the editor role.
async fn require_for_editors(s: &Services, admin: &str) {
    let on = json!({"require_two_factor": true});
    let r = send(s, "PATCH", "/roles/editor", Some(admin), on).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["data"]["require_two_factor"], true);
}

#[tokio::test]
async fn requiring_it_for_your_own_role_before_you_have_it_is_refused() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let own = json!({"require_two_factor": true});
        let r = send(&s, "PATCH", "/roles/administrator", Some(&admin), own).await;
        assert_eq!(
            (r.status, code(&r)),
            (409, json!("STATE_CONFLICT")),
            "{}",
            r.body
        );
    })
    .await;
}

#[tokio::test]
async fn the_person_is_limited_to_the_setup_until_it_is_done() {
    with_env(true, |env| async move {
        let (s, admin, editor) = as_admin_and_editor(&env).await;
        let items = |t: String| {
            let s = s.clone();
            async move { send(&s, "GET", "/items/articles", Some(&t), Value::Null).await }
        };
        assert_eq!(items(editor.clone()).await.status, 200);
        // Issue #576: everyone who signs in holds the public grants, never the public role's settings.
        let public = format!("/roles/{}", headla_core::ANON_ROLE);
        let on = json!({"require_two_factor": true});
        assert_eq!(
            send(&s, "PATCH", &public, Some(&admin), on).await.status,
            200
        );
        assert_eq!(items(editor.clone()).await.status, 200);
        let who = send(&s, "GET", "/users/me", Some(&editor), Value::Null).await;
        assert_eq!(who.body["data"]["two_factor_setup_required"], false);
        require_for_editors(&s, &admin).await;

        let blocked = items(editor.clone()).await;
        assert_eq!(
            (blocked.status, code(&blocked)),
            (403, json!("SECOND_FACTOR_SETUP_REQUIRED"))
        );
        assert_eq!(
            blocked.body["type"],
            "https://headla.com/problems/second-factor-setup-required"
        );
        let hold = send(&s, "GET", "/users", Some(&editor), Value::Null).await;
        assert_eq!(code(&hold), json!("SECOND_FACTOR_SETUP_REQUIRED"));
        let who = send(&s, "GET", "/users/me", Some(&editor), Value::Null).await;
        assert_eq!(who.status, 200);
        assert_eq!(who.body["data"]["two_factor_setup_required"], true);
        // Issue #1374: the setup page reads the project's name; the version is not for a person who has not finished.
        let read = json!({"role": "editor", "collection": "headla:settings", "privilege": "select", "effect": "allow"});
        let given = send(&s, "POST", "/permissions", Some(&admin), read).await;
        assert_eq!(given.status, 200, "{}", given.body);
        let info = send(&s, "GET", "/server/info", Some(&editor), Value::Null).await;
        assert_eq!((info.status, &info.body["data"]["demo"]), (200, &json!(true)));
        assert!(info.body["data"]["version"].is_null(), "{}", info.body);
        // A fresh sign-in is the same.
        let fresh = token(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(
            code(&items(fresh).await),
            json!("SECOND_FACTOR_SETUP_REQUIRED")
        );
    })
    .await;
}

#[tokio::test]
async fn setting_it_up_lifts_the_limit_and_it_can_no_longer_be_turned_off() {
    with_env(true, |env| async move {
        let (s, admin, mut editor) = as_admin_and_editor(&env).await;
        require_for_editors(&s, &admin).await;
        let (secret, _) = turn_on(&s, &mut editor).await;
        let items = send(&s, "GET", "/items/articles", Some(&editor), Value::Null).await;
        assert_eq!(items.status, 200);
        let who = send(&s, "GET", "/users/me", Some(&editor), Value::Null).await;
        assert_eq!(who.body["data"]["two_factor_setup_required"], false);
        assert_eq!(who.body["data"]["two_factor_required"], true);
        let next = next_code(&env, &secret).await;
        let body = json!({"password": EDITOR_PW, "code": next});
        let off = send(&s, "POST", "/auth/2fa/disable", Some(&editor), body).await;
        assert_eq!(
            (off.status, code(&off)),
            (409, json!("STATE_CONFLICT")),
            "{}",
            off.body
        );
    })
    .await;
}

/// Issue #1197. The closest tests are the two above: the editor holds the role with the rule itself there, and this person must hold
/// it only through the base of their role.
#[tokio::test]
async fn the_setup_only_mode_applies_until_two_factor_is_set_up() {
    with_env(true, |env| async move {
        let (s, admin, mut author) = as_admin_and_author(&env).await;
        env.base_role("author", "editor").await.unwrap();
        assert_eq!(
            call(&s, "GET", "/items/articles", &author).await.status,
            200
        );
        require_for_editors(&s, &admin).await;
        let blocked = call(&s, "GET", "/items/articles", &author).await;
        assert_eq!(
            (blocked.status, code(&blocked)),
            (403, json!("SECOND_FACTOR_SETUP_REQUIRED"))
        );
        let flags = |who: &common::Answer| {
            let me = &who.body["data"];
            [&me["two_factor_required"], &me["two_factor_setup_required"]].map(Value::as_bool)
        };
        let who = call(&s, "GET", "/users/me", &author).await;
        assert_eq!(flags(&who), [Some(true), Some(true)], "{}", who.body);
        let (secret, _) = turn_on(&s, &mut author).await;
        assert_eq!(
            call(&s, "GET", "/items/articles", &author).await.status,
            200
        );
        let who = call(&s, "GET", "/users/me", &author).await;
        assert_eq!(flags(&who), [Some(true), Some(false)], "{}", who.body);
        let body = json!({"password": AUTHOR_PW, "code": next_code(&env, &secret).await});
        let off = send(&s, "POST", "/auth/2fa/disable", Some(&author), body).await;
        assert_eq!((off.status, code(&off)), (409, json!("STATE_CONFLICT")));
    })
    .await;
}
