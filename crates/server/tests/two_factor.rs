//! Two-factor sign-in through the real router and PostgreSQL (OWASP ASVS V2.8, V2.6): sign-in
//! needs the code once it is on, recovery codes work once, a role that requires it forces
//! the setup, and an administrator can reset it.

mod common;

use common::api::as_admin_and_editor;
use common::{call, code, login, login_with, next_code, send, token, turn_on};
use headla_core::PER_EMAIL;
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn signing_in_needs_the_code_once_two_factor_is_on() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mut access = token(&s, "editor@example.com", EDITOR_PW).await;
        let (secret, _) = turn_on(&s, &mut access).await;
        let status = send(&s, "GET", "/auth/2fa", Some(&access), Value::Null).await;
        assert_eq!(status.body["data"]["enabled"], true);

        // Password only: asked for a code (and not counted as a failure).
        let bare = login(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(
            (bare.status, code(&bare)),
            (401, json!("SECOND_FACTOR_REQUIRED"))
        );
        assert_eq!(
            bare.body["type"],
            "https://headla.com/problems/second-factor-required"
        );
        // A wrong code, and a wrong password with a code, give the answers they should.
        let wrong = login_with(&s, "editor@example.com", EDITOR_PW, "000000").await;
        assert_eq!(
            (wrong.status, code(&wrong)),
            (401, json!("INVALID_SECOND_FACTOR"))
        );
        let bad_pw = login_with(&s, "editor@example.com", "wrong wrong wrong", "000000").await;
        assert_eq!(
            (bad_pw.status, code(&bad_pw)),
            (401, json!("INVALID_CREDENTIALS"))
        );
        // The code of the next 30 seconds (the setup used this one's step) signs in, once.
        let next = next_code(&env, &secret).await;
        let ok = login_with(&s, "editor@example.com", EDITOR_PW, &next).await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        let again = login_with(&s, "editor@example.com", EDITOR_PW, &next).await;
        assert_eq!(
            (again.status, code(&again)),
            (401, json!("INVALID_SECOND_FACTOR"))
        );
    })
    .await;
}

#[tokio::test]
async fn a_recovery_code_signs_in_once() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mut access = token(&s, "editor@example.com", EDITOR_PW).await;
        let (_, codes) = turn_on(&s, &mut access).await;
        let first = login_with(&s, "editor@example.com", EDITOR_PW, &codes[0]).await;
        assert_eq!(first.status, 200, "{}", first.body);
        let second = login_with(&s, "editor@example.com", EDITOR_PW, &codes[0]).await;
        assert_eq!(
            (second.status, code(&second)),
            (401, json!("INVALID_SECOND_FACTOR"))
        );
        let other = login_with(&s, "editor@example.com", EDITOR_PW, &codes[1]).await;
        assert_eq!(other.status, 200);
        // Stored as Argon2id hashes only (ASVS 5.0.0 V6.5.2: 48-bit codes need a password hash).
        let stored: Vec<(String,)> = sqlx::query_as("SELECT code_hash FROM headla_recovery_codes")
            .fetch_all(&env.db.pool)
            .await
            .unwrap_or_default();
        assert_eq!(stored.len(), 10);
        assert!(stored.iter().all(
            |(h,)| h.starts_with("$argon2id$") && !codes.iter().any(|c| h.contains(c.as_str()))
        ));
        // The salt is in the PHC string, so the table has no separate salt column.
        let salt_column: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM information_schema.columns
             WHERE table_schema = current_schema()
               AND table_name = 'headla_recovery_codes' AND column_name = 'salt'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap_or((1,));
        assert_eq!(salt_column.0, 0);
        let used: (i64,) =
            sqlx::query_as("SELECT count(*) FROM headla_recovery_codes WHERE used IS NOT NULL")
                .fetch_one(&env.db.pool)
                .await
                .unwrap_or((0,));
        assert_eq!(used.0, 2);
        // The secret is encrypted at rest.
        let secret: (Option<String>,) = sqlx::query_as(
            "SELECT totp_secret_enc FROM headla_users WHERE email = 'editor@example.com'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap_or((None,));
        assert!(secret.0.unwrap_or_default().starts_with("v2:"));
    })
    .await;
}

#[tokio::test]
async fn it_is_turned_off_with_the_password_and_a_code() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let editor = token(&s, "editor@example.com", EDITOR_PW).await;
        // The demo password is short; without two-factor sign-in a password needs 15 characters
        // (NIST SP 800-63B-4), so it has to be replaced before two-factor can be turned off.
        let long = "a long editor passphrase";
        let change = json!({"current_password": EDITOR_PW, "new_password": long});
        let changed = send(&s, "POST", "/auth/password/change", Some(&editor), change).await;
        assert_eq!(changed.status, 200, "{}", changed.body);
        let mut editor = changed.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let (secret, _) = turn_on(&s, &mut editor).await;
        let next = next_code(&env, &secret).await;
        let off = |password: &'static str| {
            let (s, editor, next) = (s.clone(), editor.clone(), next.clone());
            async move {
                let body = json!({"password": password, "code": next});
                send(&s, "POST", "/auth/2fa/disable", Some(&editor), body).await
            }
        };
        let no_pw = off("nope nope nope").await;
        assert_eq!(no_pw.status, 400);
        assert_eq!(no_pw.body["errors"][0]["field"], "password");
        let done = off("a long editor passphrase").await;
        assert_eq!(done.status, 200, "{}", done.body);
        assert_eq!(
            login(&s, "editor@example.com", "a long editor passphrase")
                .await
                .status,
            200
        );
    })
    .await;
}

/// The author with two-factor sign-in on: their token and their id.
async fn author_with_two_factor(s: &common::Services) -> (String, String) {
    let mut author = token(s, "author@example.com", AUTHOR_PW).await;
    turn_on(s, &mut author).await;
    let who = call(s, "GET", "/users/me", &author).await;
    let id = who.body["data"]["id"].as_str().unwrap_or("").to_string();
    (author, id)
}

#[tokio::test]
async fn an_administrator_can_reset_it_for_a_lost_device() {
    with_env(true, |env| async move {
        let (s, admin, editor) = as_admin_and_editor(&env).await;
        let (author, id) = author_with_two_factor(&s).await;
        let path = format!("/users/{id}/2fa");
        let proof = json!({"password": ADMIN_PW});
        let editor_try = send(&s, "DELETE", &path, Some(&editor), proof.clone()).await;
        assert_eq!(editor_try.status, 403);
        // Issue #564: a bearer token alone is not enough; the administrator proves who they are again.
        for body in [Value::Null, json!({"password": "not the admin password"})] {
            let refused = send(&s, "DELETE", &path, Some(&admin), body).await;
            assert_eq!(refused.status, 400, "{}", refused.body);
            assert_eq!(refused.body["errors"][0]["field"], "password");
        }
        assert_eq!(call(&s, "GET", "/users/me", &author).await.status, 200);
        // One's own second factor is turned off through /auth/2fa/disable, never here.
        let me = call(&s, "GET", "/users/me", &admin).await;
        let own_id = me.body["data"]["id"].as_str().unwrap_or("").to_string();
        let own = format!("/users/{own_id}/2fa");
        let own_try = send(&s, "DELETE", &own, Some(&admin), proof.clone()).await;
        assert_eq!(own_try.status, 403, "{}", own_try.body);
        assert_eq!(call(&s, "GET", "/users/me", &admin).await.status, 200);
        let version = "SELECT token_version::int8 FROM headla_users WHERE id = $1";
        let read = || {
            sqlx::query_scalar::<_, i64>(version)
                .bind(&id)
                .fetch_one(&env.db.pool)
        };
        let before = read().await.unwrap_or(-1);
        // Issue #791: an unknown person is refused as forbidden (#889), and the proof is not checked for them.
        let nobody = "/users/0190d1c4-0000-7000-8000-000000000000/2fa";
        let missing = send(&s, "DELETE", nobody, Some(&admin), proof.clone()).await;
        assert_eq!(missing.status, 403, "{}", missing.body);
        let reset = send(&s, "DELETE", &path, Some(&admin), proof).await;
        assert_eq!(reset.status, 204, "{}", reset.body);
        // Issue #747: the reset raises the person's token version in its own transaction.
        assert_eq!(
            read().await.unwrap_or(-1),
            before + 1,
            "the version is raised"
        );
        // Signed out everywhere, and a plain sign-in works again.
        assert_eq!(call(&s, "GET", "/users/me", &author).await.status, 401);
        assert_eq!(login(&s, "author@example.com", AUTHOR_PW).await.status, 200);
    })
    .await;
}

// Issue #791. Closest test: `an_administrator_can_reset_it_for_a_lost_device` above. It cannot be extended: it ends with a
// working reset, and this one locks the administrator out of fresh proof, which every later step of that test needs.
#[tokio::test]
async fn wrong_passwords_for_a_reset_count_for_the_reauth_limit() {
    with_env(true, |env| async move {
        let (s, admin, _) = as_admin_and_editor(&env).await;
        let (author, id) = author_with_two_factor(&s).await;
        let path = format!("/users/{id}/2fa");
        for i in 0..PER_EMAIL.free {
            let wrong = json!({"password": format!("not the admin password {i}")});
            let refused = send(&s, "DELETE", &path, Some(&admin), wrong).await;
            assert_eq!(refused.status, 400, "wrong one {i}: {}", refused.body);
        }
        // The administrator is locked out of fresh proof: even the right password waits, and nothing changes.
        let right = json!({"password": ADMIN_PW});
        let locked = send(&s, "DELETE", &path, Some(&admin), right).await;
        assert_eq!(locked.status, 429, "{}", locked.body);
        assert_eq!(call(&s, "GET", "/users/me", &author).await.status, 200);
    })
    .await;
}
