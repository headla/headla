//! A password reset does not switch two-factor sign-in off (OWASP ASVS V6.4.3, and the OWASP
//! Forgot Password Cheat Sheet, "Account Recovery After Suspected Compromise"): the new
//! password still needs a code at sign-in.

mod common;

use common::links::secret_in;
use common::{code, login, login_with, mails, next_code, send, token, turn_on};
use headla_testkit::with_env;
use headla_testkit::EDITOR_PW;
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn a_reset_sets_a_new_password_but_the_second_factor_is_still_asked_for() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let workers = env.mail_workers();
        let mut editor = token(&s, "editor@example.com", EDITOR_PW).await;
        let (secret, _) = turn_on(&s, &mut editor).await;

        let asked = send(
            &s,
            "POST",
            "/auth/password/forgot",
            None,
            json!({"email": "editor@example.com"}),
        )
        .await;
        assert_eq!(asked.status, 202);
        let sent = mails(&env, 1).await;
        let link = secret_in(sent.first().map(String::as_str).unwrap_or(""));
        let body = json!({"token": link, "password": "a brand new password 91"});
        let set = send(&s, "POST", "/auth/password/set", None, body).await;
        assert_eq!(set.status, 204, "{}", set.body);

        // The reset gave no session and did not remove the second factor.
        assert_eq!(
            send(&s, "GET", "/users/me", Some(&editor), Value::Null)
                .await
                .status,
            401
        );
        let bare = login(&s, "editor@example.com", "a brand new password 91").await;
        assert_eq!(
            (bare.status, code(&bare)),
            (401, json!("SECOND_FACTOR_REQUIRED"))
        );
        let next = next_code(&env, &secret).await;
        let ok = login_with(&s, "editor@example.com", "a brand new password 91", &next).await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        workers.stop().await;
    })
    .await;
}
