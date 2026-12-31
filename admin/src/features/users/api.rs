//! `/users`: accounts and their roles.

use crate::api::enc;
use crate::api::pages::every;
use crate::api::typed::{
    ask, ask_refused, bare, read, send, send_only, send_only_refused, send_refused,
};
use crate::api::Refused;
use crate::app::state::{AppState, Rights};
use headla_wire::auth::{Proof, Session, SessionsEnded};
use headla_wire::users::{
    LanguageChange, Me, NewUser, Preferences, PreferencesChange, ReadingChange, User, UserChange,
};

/// One user (their roles included).
pub async fn one(st: AppState, id: &str) -> Result<User, String> {
    read(st, &format!("/users/{id}")).await
}

/// The signed-in person, with what the admin shows them.
pub async fn me(st: AppState) -> Result<Me, Refused> {
    ask_refused(st, "/users/me").await
}

/// A person's sessions (their own, or anyone's with the users grant).
pub async fn sessions(st: AppState, id: &str) -> Result<Vec<Session>, String> {
    read(st, &format!("/users/{id}/sessions")).await
}

/// Sign one session of a person out.
pub async fn end_session(st: AppState, id: &str, session: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/users/{id}/sessions/{session}")).await
}

/// Sign every session of a person out: how many the server ended.
pub async fn end_sessions(st: AppState, id: &str) -> Result<u64, String> {
    let ended: SessionsEnded =
        ask(st, "DELETE", &format!("/users/{id}/sessions?return=count")).await?;
    Ok(ended.ended)
}

/// Lift the account lock of a person (issue #283).
pub async fn unlock(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "POST", &format!("/users/{id}/unlock")).await
}

/// Turn two-factor sign-in off for a person who lost their device: the administrator's password (or a code) proves who
/// they are again (issue #564).
pub async fn reset_two_factor(
    st: AppState,
    id: &str,
    (password, code): (&str, &str),
) -> Result<(), Refused> {
    let proof = Proof {
        password: password.to_string(),
        code: code.to_string(),
    };
    send_only_refused(st, "DELETE", &format!("/users/{id}/2fa"), &proof).await
}

/// Every user, read page by page, or the refusal with its `code` (a person without the grant on users is refused with `PERMISSION_DENIED`).
pub async fn listed(st: AppState) -> Result<Vec<User>, Refused> {
    every(st, "/users", |u: &User| &u.id).await
}

pub async fn all(st: AppState) -> Result<Vec<User>, String> {
    sorted(st, None).await
}

/// The people a page of another subject names others by (who saved a draft, who made a version). None for a person who may not read
/// people, who are then not asked for ([`Rights::ask`]), and when the read failed.
pub async fn known(st: AppState) -> Option<Vec<User>> {
    Rights::ask(st, "headla:users", all(st)).await
}

/// [`known`], empty when they are not.
pub async fn to_name(st: AppState) -> Vec<User> {
    known(st).await.unwrap_or_default()
}

/// Every user, read page by page, sorted by the API (`email`, `-last_access`, …).
pub async fn sorted(st: AppState, sort: Option<String>) -> Result<Vec<User>, String> {
    let path = match sort {
        Some(s) => format!("/users?sort={}", enc(&s)),
        None => "/users".to_string(),
    };
    let list = every(st, &path, |u: &User| &u.id).await;
    list.map_err(|r| r.message)
}

/// Create a user; the answer is the new person (the page of them opens).
pub async fn create(st: AppState, body: &NewUser) -> Result<User, String> {
    changed(send(st, "POST", "/users", body).await)
}

/// A change to the people that succeeded drops the people the pickers keep, so they show it (issue #393).
fn changed<T, E>(answer: Result<T, E>) -> Result<T, E> {
    if answer.is_ok() {
        super::people::forget();
    }
    answer
}

/// Change a user; nothing reads the answer.
pub async fn change(st: AppState, id: &str, body: &UserChange) -> Result<(), String> {
    changed(send_only(st, "PATCH", &format!("/users/{id}"), body).await)
}

/// Change a user: the person as stored after it. A refusal keeps its code and fields, so the page can say which change was refused (issue #508).
pub async fn change_refused(st: AppState, id: &str, body: &UserChange) -> Result<User, Refused> {
    changed(send_refused(st, "PATCH", &format!("/users/{id}"), body).await)
}

/// Invite a person by email (`email`, names, roles); they choose their own password from the link. The answer is the invited person
/// (their page opens).
pub async fn invite(st: AppState, body: &NewUser) -> Result<User, String> {
    changed(send(st, "POST", "/users/invite", body).await)
}

/// Send a new invite link.
pub async fn resend_invite(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "POST", &format!("/users/{id}/invite")).await
}

pub async fn set_roles(st: AppState, id: &str, roles: Vec<String>) -> Result<(), String> {
    let change = UserChange {
        roles: Some(roles),
        ..UserChange::default()
    };
    self::change(st, id, &change).await
}

pub async fn remove(st: AppState, id: &str) -> Result<(), String> {
    changed(bare(st, "DELETE", &format!("/users/{id}")).await)
}

/// Save the language the signed-in person chose for the admin (none: follow the browser).
pub async fn save_language(st: AppState, language: Option<&str>) -> Result<Preferences, String> {
    let body = LanguageChange {
        language: language.map(String::from),
    };
    send(st, "PATCH", "/users/me/preferences", &body).await
}

/// Save the time zone the signed-in person chose (none: the project's default, else the browser's); the answer is what was saved.
pub async fn save_time_zone(st: AppState, zone: Option<&str>) -> Result<Preferences, String> {
    let body = serde_json::json!({ "time_zone": zone });
    send(st, "PATCH", "/users/me/preferences", &body).await
}

/// Save the theme the signed-in person chose (and the custom theme when it changes); the answer is what was saved.
pub async fn save_preferences(
    st: AppState,
    body: &PreferencesChange,
) -> Result<Preferences, String> {
    send(st, "PATCH", "/users/me/preferences", body).await
}

/// Save the size of the text and the font the signed-in person chose; the answer is what was saved.
pub async fn save_reading(st: AppState, body: &ReadingChange) -> Result<Preferences, String> {
    send(st, "PATCH", "/users/me/preferences", body).await
}
