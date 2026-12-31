//! Email settings and sign-in notices through the real router and PostgreSQL: the SMTP
//! password is stored sealed, and a sign-in from a new browser is reported once.

mod common;

use common::{access_token, mails, send, send_with};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn the_smtp_password_is_stored_sealed_and_only_its_presence_is_shown() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let body = json!({
            "smtp_host": "smtp.example.com", "smtp_port": 587, "smtp_security": "starttls",
            "smtp_username": "mailer", "smtp_password": "hunter2-secret",
            "mail_from": "Team <team@example.com>",
        });
        let saved = send(&s, "PATCH", "/settings", Some(&admin), body).await;
        assert_eq!(saved.status, 200, "{}", saved.body);
        let read = send(&s, "GET", "/settings", Some(&admin), Value::Null).await;
        let shown = read.body["data"].clone();
        assert_eq!(
            (
                shown["smtp_host"].clone(),
                shown["smtp_password_set"].clone()
            ),
            (json!("smtp.example.com"), json!(true))
        );
        assert!(!read.body.to_string().contains("hunter2"));
        let stored: (Option<String>,) =
            sqlx::query_as("SELECT smtp_password_enc FROM headla_settings")
                .fetch_one(&env.db.pool)
                .await
                .unwrap();
        let sealed = stored.0.unwrap_or_default();
        assert!(
            sealed.starts_with("v2:") && !sealed.contains("hunter2"),
            "{sealed}"
        );
        let public = send(&s, "GET", "/settings", None, Value::Null).await;
        assert!(
            public.body["data"].get("smtp_host").is_none(),
            "email settings are private"
        );
        let log = send(
            &s,
            "GET",
            "/activity?collection=settings",
            Some(&admin),
            Value::Null,
        )
        .await;
        assert!(!log.body.to_string().contains("hunter2") && !log.body.to_string().contains("v2:"));
    })
    .await;
}

#[tokio::test]
async fn a_sign_in_from_a_new_browser_is_reported_and_a_known_one_is_not() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let workers = env.mail_workers();
        let body = json!({"email": "editor@example.com", "password": EDITOR_PW});
        let agent = |name: &'static str| [("user-agent", name)];
        for name in ["Firefox/130", "Firefox/130", "Safari/17"] {
            let a = send_with(&s, "POST", "/auth/login", None, body.clone(), &agent(name)).await;
            assert_eq!(a.status, 200);
        }
        let mail = mails(&env, 1).await.first().cloned().unwrap_or_default();
        assert!(
            mail.contains("Subject: New sign-in to Headla Demo") && mail.contains("Safari/17"),
            "{mail}"
        );
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(env.mails().len(), 1, "only the second device was news");
        workers.stop().await;
    })
    .await;
}
