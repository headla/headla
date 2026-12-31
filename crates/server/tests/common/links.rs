//! The links of the messages the server tests read (issue #533): the services with workers that deliver the mail, the
//! secret a link carries, and the body that asks for a new email address.

use super::{access_token, Services};
use headla_jobs::Workers;
use serde_json::{json, Value};
use std::sync::Arc;

/// The secret in the first link of a message.
pub fn secret_in(mail: &str) -> String {
    let after = mail.split("token=").nth(1).unwrap_or("");
    after
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect()
}

/// The body of `POST /auth/email/change`: the new address and the password asked again.
pub fn ask(new: &str, password: &str) -> Value {
    json!({"new_email": new, "password": password})
}

/// The services of `env`, workers that deliver its mail, and the access token of `email` signed in with `password`.
pub async fn with_mail(
    env: &headla_testkit::Env,
    email: &str,
    password: &str,
) -> (Services, Workers, String) {
    let s: Services = Arc::new(env.offline_services());
    let workers = env.mail_workers();
    let token = access_token(&s, email, password).await;
    (s, workers, token)
}
