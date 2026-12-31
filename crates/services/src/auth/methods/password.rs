//! The `password` sign-in method: an email and a password. An unknown email costs the same Argon2id work as a
//! wrong password, and an unknown email, a wrong password and an account that is not active are one answer from
//! the outside (the engine gives it); the real reason goes to the log and the activity list.

use super::{AuthMethod, Env, Flow, Proof, Refusal, Step, Subject};
use crate::auth::{hash_password, passwords, rejection, verify_password};
use async_trait::async_trait;
use headla_core::presentation::Meta;
use headla_core::{Entry, User};
use serde_json::Value;

/// Email and password.
#[derive(Debug)]
pub struct Password;

pub static ENTRY: Password = Password;

impl Entry for Password {
    fn id(&self) -> &'static str {
        "password"
    }

    fn order(&self) -> u16 {
        10
    }
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(Value::as_str).unwrap_or("")
}

#[async_trait]
impl AuthMethod for Password {
    fn meta(&self) -> Meta {
        Meta {
            label: "Password",
            description: "An email address and a password.",
            icon: "key-round",
        }
    }

    fn flow(&self) -> Flow {
        Flow::Credentials
    }

    fn who(&self, input: &Value) -> Option<String> {
        Some(text(input, "email").to_string())
    }

    async fn start(&self, env: Env<'_>, input: &Value) -> Result<Step, Refusal> {
        let (email, password) = (text(input, "email"), text(input, "password"));
        let user = env.users.by_email(email).await?;
        // An unknown email costs the same Argon2id work as a wrong password.
        let hash = match &user {
            Some(u) => u.password_hash.clone(),
            None => passwords::dummy_hash().to_string(),
        };
        let ok = verify_password(password, &hash).await?;
        if let Some(reason) = rejection(&user, ok) {
            return Err(Refusal::Rejected {
                reason,
                user: user.map(Box::new),
            });
        }
        let Some(user) = user else {
            return Err(Refusal::Rejected {
                reason: "unknown_email",
                user: None,
            });
        };
        Ok(Step::Done(Box::new(Proof {
            method: "password",
            subject: Subject::Account(user.id.clone()),
            email: Some(user.email.clone()),
            email_verified: true,
            name: None,
            amr: vec!["password"],
            account: Some(user),
            second_factor_done: false,
            identity: None,
        })))
    }

    /// Renew a hash that is weaker than one of today (issue #1506). It comes after the sign-in is complete, so the time it takes tells
    /// nothing to someone who has only the password of an account that is locked or asks for a code.
    async fn after_sign_in(&self, env: Env<'_>, input: &Value, user: &User) {
        if !passwords::is_outdated(&user.password_hash) {
            return;
        }
        let renewed = async {
            let hash = hash_password(text(input, "password")).await?;
            env.users
                .renew_password_hash(&user.id, &user.password_hash, &hash)
                .await
        };
        match renewed.await {
            Ok(true) => tracing::info!(user = %user.id, "password hash renewed at the cost of today"),
            Ok(false) => {
                tracing::info!(user = %user.id, "password hash not renewed: another one was stored meanwhile")
            }
            Err(e) => {
                tracing::warn!(user = %user.id, error = %e, "could not renew the password hash")
            }
        }
    }
}
