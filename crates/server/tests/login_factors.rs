//! The activity entry of a successful sign-in says which factors proved who it was (issue #78; ASVS
//! 5.0.0 V16.3.1: "additional metadata, such as the type of authentication or factors used"): the
//! password alone, the password and an authenticator code, or the password and a recovery code.

mod common;

use common::{login, login_with, next_code, token, turn_on};
use headla_testkit::{with_env, Env, AUTHOR_PW, EDITOR_PW};
use std::sync::Arc;

/// The `factors` of every `login` entry of the person, oldest first.
async fn factors(env: &Env, email: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT a.after ->> 'factors' FROM headla_activity a JOIN headla_users u ON u.id = a.item
         WHERE a.action = 'login' AND u.email = $1 ORDER BY a.id",
    )
    .bind(email)
    .fetch_all(&env.db.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_sign_in_records_the_password_alone_the_authenticator_code_or_the_recovery_code() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        assert_eq!(login(&s, "author@example.com", AUTHOR_PW).await.status, 200);
        assert_eq!(factors(&env, "author@example.com").await, ["password"]);

        let mut access = token(&s, "editor@example.com", EDITOR_PW).await;
        let (secret, codes) = turn_on(&s, &mut access).await;
        let before = factors(&env, "editor@example.com").await;
        assert_eq!(before, ["password"], "the sign-in that set two-factor up");
        let code = next_code(&env, &secret).await;
        assert_eq!(
            login_with(&s, "editor@example.com", EDITOR_PW, &code)
                .await
                .status,
            200
        );
        assert_eq!(
            login_with(&s, "editor@example.com", EDITOR_PW, &codes[0])
                .await
                .status,
            200
        );
        let all = factors(&env, "editor@example.com").await;
        assert_eq!(all, ["password", "password+totp", "password+recovery_code"]);
        // The entry names the kind of factor, never the code.
        let stored: Vec<String> =
            sqlx::query_scalar("SELECT after::text FROM headla_activity WHERE action = 'login'")
                .fetch_all(&env.db.pool)
                .await
                .unwrap();
        assert!(
            stored
                .iter()
                .all(|t| !t.contains(&code) && !t.contains(&codes[0])),
            "{stored:?}"
        );
    })
    .await;
}
