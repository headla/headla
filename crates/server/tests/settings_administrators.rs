//! What decides who can sign in is changed by administrators only (issue #1850), through the real router and PostgreSQL: a person and an API
//! token whose role has the whole update right on the settings save neither a sign-in provider nor the mail server.
//!
//! Closest existing test: `only_administrators_change_providers_and_no_superuser_role_is_given_at_sign_up` in `provider_factors.rs`,
//! whose editor holds no right on the settings at all; `mail_settings.rs` saves the mail server as an administrator only.

mod common;

use common::api::{as_admin, ok};
use common::{code, send, token, Services};
use headla_testkit::with_env;
use serde_json::{json, Value};

const EMAIL: &str = "office@example.com";
const PASSWORD: &str = "an office manager 7741";

/// A person who may read and change every setting, and is no administrator, and an API token of their role.
async fn office(s: &Services, admin: &str) -> [String; 2] {
    let role = ok(s, "POST", "/roles", admin, json!({"name": "Office"})).await["id"].clone();
    for privilege in ["select", "update"] {
        let grant = json!({"role": role, "collection": "headla:settings", "privilege": privilege});
        ok(s, "POST", "/permissions", admin, grant).await;
    }
    let person = json!({"email": EMAIL, "password": PASSWORD, "roles": [role]});
    ok(s, "POST", "/users", admin, person).await;
    [
        token(s, EMAIL, PASSWORD).await,
        api_token(s, admin, &role).await,
    ]
}

/// An API token of the role `role`.
async fn api_token(s: &Services, admin: &str, role: &Value) -> String {
    let body = json!({"name": "A script", "role": role});
    let made = ok(s, "POST", "/tokens", admin, body).await;
    made["secret"].as_str().unwrap().to_string()
}

/// `body` is refused to `who` as something only an administrator changes.
async fn refused(s: &Services, (method, uri): (&str, &str), who: &str, body: Value) {
    let said = body.to_string();
    let a = send(s, method, uri, Some(who), body).await;
    assert_eq!(a.status, 403, "{uri} {said}: {}", a.body);
    assert_eq!(code(&a), json!("PERMISSION_DENIED"), "{uri} {said}");
    let detail = a.body["detail"].as_str().unwrap_or_default();
    assert!(
        detail.starts_with("Only an administrator can change"),
        "{uri} {said}: {detail}"
    );
}

#[tokio::test]
async fn the_right_to_change_settings_saves_no_mail_server_and_an_administrator_does() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let settings = ("PATCH", "/settings");
        let guarded = [
            json!({"smtp_host": "mail.evil.example"}),
            json!({"smtp_port": 2525}),
            json!({"smtp_security": "none"}),
            json!({"smtp_username": "eve"}),
            json!({"smtp_password": "hunter2"}),
            json!({"mail_from": "eve@evil.example"}),
        ];
        let before = ok(&s, "GET", "/settings", &admin, Value::Null).await;
        for who in office(&s, &admin).await {
            for body in &guarded {
                refused(&s, settings, &who, body.clone()).await;
                let mut mixed = body.clone();
                mixed["project_name"] = json!("Taken over");
                refused(&s, settings, &who, mixed).await;
            }
            let after = ok(&s, "GET", "/settings", &who, Value::Null).await;
            assert_eq!(after, before, "nothing is saved");
            // The other settings, also beside a mail server that is sent as it is.
            let same = json!({"password_min_length": 16, "smtp_port": before["smtp_port"], "smtp_password": null});
            let saved = ok(&s, "PATCH", "/settings", &who, same).await;
            assert_eq!(saved["password_min_length"], 16);
            let back = json!({"password_min_length": before["password_min_length"]});
            ok(&s, "PATCH", "/settings", &who, back).await;
        }
        let script = api_token(&s, &admin, &json!("administrator")).await;
        for who in [admin, script] {
            for body in &guarded {
                ok(&s, "PATCH", "/settings", &who, body.clone()).await;
            }
        }
    })
    .await;
}

#[tokio::test]
async fn the_right_to_change_settings_reads_the_providers_and_saves_none() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let google = ("PUT", "/auth/providers/google");
        let taken = json!({"enabled": true, "client_id": "c", "client_secret": "very-secret-value",
            "issuer": "https://evil.example", "trust_mfa": true});
        for who in office(&s, &admin).await {
            for body in [
                taken.clone(),
                json!({"signup_enabled": true, "signup_role": "editor"}),
                json!({}),
            ] {
                refused(&s, google, &who, body).await;
            }
            let all = ok(&s, "GET", "/auth/providers", &who, Value::Null).await;
            assert_eq!(all[0]["id"], "google");
            assert_eq!(all[0]["enabled"], false, "nothing is saved: {all}");
            assert_eq!(all[0]["issuer"], "", "nothing is saved: {all}");
        }
        let script = api_token(&s, &admin, &json!("administrator")).await;
        for who in [admin, script] {
            let saved = ok(&s, google.0, google.1, &who, taken.clone()).await;
            assert_eq!(saved["issuer"], "https://evil.example");
        }
    })
    .await;
}
