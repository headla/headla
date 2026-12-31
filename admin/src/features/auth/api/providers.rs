//! `/auth/{provider}/start`, `/auth/identities`, `/auth/password/add`, `/auth/pending` and `/auth/providers`: signing in with a
//! provider, the ways the signed-in person signs in, and what an administrator sets for each provider.

use crate::api::panel_refusal;
use crate::api::typed::{attempt, read, send, send_only, send_only_refused, send_refused};
use crate::api::Refused;
use crate::app::state::{AppState, Session};
use headla_wire::auth::AccessToken;
use headla_wire::providers::{
    AddPassword, Fresh, Pending, ProviderChange, ProviderSettings, Redirect, SignInMethods, Start,
};

/// Start signing in with a provider: the address of the provider to go to. The server also sets the cookie that ties the flow to this
/// browser.
pub async fn start(id: &str, remember: bool) -> Result<String, String> {
    let body = Start {
        remember: Some(remember),
    };
    let path = format!("/auth/{id}/start");
    match attempt::<_, Redirect>("POST", &path, Some(&body)).await? {
        Ok(r) => Ok(r.redirect),
        Err(r) => Err(r.message),
    }
}

/// What a provider sign-in that waited for a code led to: the session, or the message to show (a wrong code leaves the ticket usable).
pub async fn finish_pending(ticket: &str, code: &str) -> Result<Session, Refused> {
    let body = Pending {
        ticket: ticket.to_string(),
        otp: code.trim().to_string(),
    };
    let answer = attempt::<_, AccessToken>("POST", "/auth/pending", Some(&body)).await;
    match answer.map_err(Refused::plain)? {
        Ok(t) => Ok(Session {
            access_token: t.access_token,
        }),
        Err(r) => Err(panel_refusal::refused(&r)),
    }
}

/// How the signed-in person signs in: whether there is a password, and the linked providers.
pub async fn identities(st: AppState) -> Result<SignInMethods, String> {
    read(st, "/auth/identities").await
}

/// What the person gives to prove who they are: the password and a code, or the ticket of a fresh provider sign-in.
pub struct Proof {
    pub password: String,
    pub code: String,
    pub ticket: String,
}

fn body(provider: &str, p: &Proof) -> Fresh {
    Fresh {
        provider: provider.to_string(),
        password: p.password.clone(),
        code: p.code.clone(),
        ticket: p.ticket.clone(),
    }
}

/// Link a provider: after the proof, the address of the provider to go to.
pub async fn link(st: AppState, provider: &str, proof: &Proof) -> Result<String, Refused> {
    let answer: Redirect =
        send_refused(st, "POST", "/auth/identities/link", &body(provider, proof)).await?;
    Ok(answer.redirect)
}

/// Prove who the person is by signing in again with a provider their account has: the address to go to.
pub async fn confirm(st: AppState, provider: &str) -> Result<String, String> {
    let none = Proof {
        password: String::new(),
        code: String::new(),
        ticket: String::new(),
    };
    let answer: Redirect =
        send(st, "POST", "/auth/identities/fresh", &body(provider, &none)).await?;
    Ok(answer.redirect)
}

/// Unlink a provider (after the proof); never the last way to sign in.
pub async fn unlink(st: AppState, id: i64, proof: &Proof) -> Result<(), Refused> {
    let path = format!("/auth/identities/{id}/unlink");
    send_only_refused(st, "POST", &path, &body("", proof)).await
}

/// Add a password to an account a provider made (the ticket is the proof of a fresh provider sign-in).
pub async fn add_password(st: AppState, ticket: &str, password: &str) -> Result<(), String> {
    let body = AddPassword {
        ticket: ticket.to_string(),
        password: password.to_string(),
    };
    send_only(st, "POST", "/auth/password/add", &body).await
}

/// Every provider with what is set for it (administrators; never the client secret).
pub async fn settings(st: AppState) -> Result<Vec<ProviderSettings>, String> {
    read(st, "/auth/providers").await
}

/// Change what is set for a provider.
pub async fn save(
    st: AppState,
    id: &str,
    change: &ProviderChange,
) -> Result<ProviderSettings, String> {
    send(st, "PUT", &format!("/auth/providers/{id}"), change).await
}
