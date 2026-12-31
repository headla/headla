//! The one password policy and the email address rules through the real router (NIST SP 800-63B-4
//! section 3.1.1.2; OWASP ASVS 5.0.0 V6.2.1, V6.2.5, V6.1.2, V6.2.11, V2.2.1, V1.3.11): 15
//! characters without two-factor sign-in and 12 with it, no composition rule, the project name and
//! the person's own words refused (also with digits), and addresses that can be sent to.

mod common;

use common::{access_token, code, mails, next_code, send, turn_on, Services};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

fn new_user(email: &str, password: &str) -> Value {
    json!({"email": email, "password": password, "first_name": "Eve", "last_name": "Stone"})
}

/// The field of the first error of a 400 answer, and its message.
fn field_of(a: &common::Answer) -> (String, String) {
    let e = &a.body["errors"][0];
    let text = |k: &str| e[k].as_str().unwrap_or("").to_string();
    (text("field"), text("message"))
}

async fn create(s: &Services, admin: &str, email: &str, password: &str) -> common::Answer {
    send(s, "POST", "/users", Some(admin), new_user(email, password)).await
}

#[tokio::test]
async fn an_account_without_two_factor_needs_fifteen_characters_with_no_composition_rule() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let short = create(&s, &admin, "a@example.com", "twelve chars").await;
        assert_eq!(short.status, 400);
        let (field, message) = field_of(&short);
        assert_eq!(field, "password");
        assert!(message.contains("at least 15"), "{message}");
        // 15 characters of lower-case words pass: no letter-and-number rule (issue #65).
        let ok = create(&s, &admin, "a@example.com", "plain words ok1").await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        let words = create(&s, &admin, "b@example.com", "just plain words here").await;
        assert_eq!(words.status, 200, "{}", words.body);
    })
    .await;
}

#[tokio::test]
async fn the_project_name_the_product_and_the_persons_own_words_are_refused_also_with_digits() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        for (email, password) in [
            ("c@example.com", "Headla Demo 2026 2026"),
            ("eve.stone@example.com", "eve.stone 1990 1990 1990"),
            ("c@example.com", "Eve Stone 1990 1990 1990"),
            ("c@example.com", "c@example.com 2026 2026"),
        ] {
            let a = create(&s, &admin, email, password).await;
            assert_eq!(a.status, 400, "{password}: {}", a.body);
            assert!(
                field_of(&a).1.contains("project name"),
                "{password}: {}",
                field_of(&a).1
            );
        }
        // Renaming the project changes the list: the new name is a context word at once.
        let renamed = json!({"project_name": "Corner Shop"});
        assert_eq!(
            send(&s, "PATCH", "/settings", Some(&admin), renamed)
                .await
                .status,
            200
        );
        let a = create(&s, &admin, "d@example.com", "CornerShop-2026-2026").await;
        assert_eq!(a.status, 400, "{}", a.body);
    })
    .await;
}

#[tokio::test]
async fn with_two_factor_on_twelve_characters_are_enough_and_the_page_is_told_the_minimum() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mut editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let me = send(&s, "GET", "/users/me", Some(&editor), Value::Null).await;
        assert_eq!(me.body["data"]["password_min_length"], 15);
        // The change of a password with the right current one: 12 is refused without two-factor.
        let change =
            |current: &str, new: &str| json!({"current_password": current, "new_password": new});
        let refused = send(
            &s,
            "POST",
            "/auth/password/change",
            Some(&editor),
            change(EDITOR_PW, "twelve chars"),
        )
        .await;
        assert_eq!(
            (refused.status, field_of(&refused).0),
            (400, "password".into())
        );
        let (secret, _) = turn_on(&s, &mut editor).await;
        let me = send(&s, "GET", "/users/me", Some(&editor), Value::Null).await;
        assert_eq!(me.body["data"]["password_min_length"], 12);
        let twelve = send(
            &s,
            "POST",
            "/auth/password/change",
            Some(&editor),
            change(EDITOR_PW, "twelve chars"),
        )
        .await;
        assert_eq!(twelve.status, 200, "{}", twelve.body);
        let editor = twelve.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        // Turning two-factor off needs a password of 15: the 12-character one has to go first.
        let body = json!({"password": "twelve chars", "code": next_code(&env, &secret).await});
        let off = send(&s, "POST", "/auth/2fa/disable", Some(&editor), body).await;
        assert_eq!(off.status, 400, "{}", off.body);
        let (field, message) = field_of(&off);
        assert!(
            field == "password" && message.contains("at least 15"),
            "{message}"
        );
        let status = send(&s, "GET", "/auth/2fa", Some(&editor), Value::Null).await;
        assert_eq!(status.body["data"]["enabled"], true, "still on");
    })
    .await;
}

#[tokio::test]
async fn a_reset_link_is_not_used_up_by_a_password_the_rules_refuse() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let workers = env.mail_workers();
        let ask = send(
            &s,
            "POST",
            "/auth/password/forgot",
            None,
            json!({"email": "editor@example.com"}),
        )
        .await;
        assert_eq!(ask.status, 202);
        let mail = mails(&env, 1).await.first().cloned().unwrap_or_default();
        let after = mail.split("token=").nth(1).unwrap_or("");
        let secret: String = after
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        let set = |p: &str| json!({"token": secret, "password": p});
        for (p, expected) in [
            ("twelve chars", "at least 15"),
            ("Headla 2026 2026 2026", "project name"),
        ] {
            let a = send(&s, "POST", "/auth/password/set", None, set(p)).await;
            assert_eq!(a.status, 400, "{p}");
            assert!(field_of(&a).1.contains(expected), "{p}: {}", field_of(&a).1);
        }
        let ok = send(
            &s,
            "POST",
            "/auth/password/set",
            None,
            set("a fine long passphrase"),
        )
        .await;
        assert_eq!(ok.status, 204, "{}", ok.body);
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn the_minimum_setting_is_fifteen_to_one_hundred_twenty_eight() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let read = send(&s, "GET", "/settings", Some(&admin), Value::Null).await;
        assert_eq!(read.body["data"]["password_min_length"], 15);
        for (n, status) in [(12, 400), (14, 400), (15, 200), (20, 200), (129, 400)] {
            let a = send(
                &s,
                "PATCH",
                "/settings",
                Some(&admin),
                json!({"password_min_length": n}),
            )
            .await;
            assert_eq!(a.status, status, "{n}: {}", a.body);
        }
        let flag = send(
            &s,
            "PATCH",
            "/settings",
            Some(&admin),
            json!({"check_breached_passwords": "yes"}),
        )
        .await;
        assert_eq!(
            (flag.status, code(&flag)),
            (400, json!("VALIDATION_FAILED"))
        );
    })
    .await;
}
