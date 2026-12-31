//! `{:?}` never writes a secret (issue #91): every request body that carries a password, a code or a
//! token prints `[redacted]` for it. The bodies are read from JSON as a client sends them.

use crate::auth::dto::account::{
    ChangePasswordBody, CodeBody, CodesBody, ConfirmEmailBody, EmailChangeBody, ProofBody,
};
use crate::auth::dto::recovery::SetPasswordBody;
use crate::auth::handlers::setup::SetupBody;
use crate::settings::dto::{LoginBody, RefreshBody};
use crate::users::dto::NewUserBody;
use serde::de::DeserializeOwned;
use serde_json::json;

const SECRET: &str = "S3CR3T-sentinel-9f3a";

/// Read `body` as `T` and check that neither form of `{:?}` holds the secret.
fn clean<T: std::fmt::Debug + DeserializeOwned>(body: serde_json::Value) -> String {
    let value: T = serde_json::from_value(body).unwrap();
    let (one, pretty) = (format!("{value:?}"), format!("{value:#?}"));
    assert!(
        !one.contains(SECRET) && !pretty.contains(SECRET),
        "a secret was printed: {pretty}"
    );
    one
}

#[test]
fn bodies_with_a_password_print_without_it() {
    clean::<LoginBody>(json!({"email": "a@b.co", "password": SECRET, "otp": SECRET}));
    clean::<SetupBody>(json!({"project_name": "Shop", "email": "a@b.co", "password": SECRET}));
    clean::<NewUserBody>(json!({"email": "a@b.co", "password": SECRET}));
    clean::<SetPasswordBody>(json!({"token": SECRET, "password": SECRET}));
    clean::<ChangePasswordBody>(json!({"current_password": SECRET, "new_password": SECRET}));
    clean::<ProofBody>(json!({"password": SECRET, "code": SECRET}));
    clean::<CodesBody>(json!({"password": SECRET, "code": SECRET, "end_other_sessions": true}));
    let shown = clean::<EmailChangeBody>(
        json!({"new_email": "new@b.co", "password": SECRET, "code": SECRET}),
    );
    assert!(
        shown.contains("new@b.co") && shown.contains("[redacted]"),
        "{shown}"
    );
}

#[test]
fn bodies_with_a_code_or_a_token_print_without_it() {
    clean::<CodeBody>(json!({"code": SECRET}));
    clean::<ConfirmEmailBody>(json!({"token": SECRET}));
    clean::<RefreshBody>(json!({"refresh_token": SECRET}));
}
