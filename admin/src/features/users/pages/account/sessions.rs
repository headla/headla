//! The list of sessions of a person (device, address, created, last active) with "Sign out"
//! per session and "Sign out everywhere". Used on your account page (`user: None`) and on the
//! Sessions tab of a user page (`user: Some(id)`).

use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::{Confirm, ErrorAlert};
use crate::components::{Loader, MomentText};
use crate::features::auth::api as auth_api;
use crate::features::auth::Reauth;
use crate::features::users::api as users_api;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::auth::Session;

/// A time of the list the way the language of the admin writes it ("25 Nov 2026 at 10:05 UTC"), in the time zone of the browser; a text that
/// is not a time is shown as it is.
pub fn when(iso: &str) -> String {
    crate::i18n::dates::formatted(
        iso,
        crate::i18n::dates::Style::DateTime,
        &crate::i18n::env(),
    )
    .unwrap_or_else(|| iso.to_string())
}

async fn load(st: AppState, user: Option<String>) -> Result<Vec<Session>, String> {
    match user {
        Some(id) => users_api::sessions(st, &id).await,
        None => auth_api::session::sessions(st).await,
    }
}

/// What the person asked to end, waiting for them to prove who they are again.
#[derive(Clone, PartialEq)]
pub enum Ask {
    /// One session of their own: (id, it is the one in use).
    One(String, bool),
    /// Every session of their own: how many the list shows (the dialog says so; the server counts what it ends).
    All(usize),
}

/// Sign one of someone else's sessions out (an administrator; no password is asked).
fn end_other(st: AppState, user: String, id: String) {
    spawn(async move {
        match users_api::end_session(st, &user, &id).await {
            Ok(()) => {
                st.notify(t!("common-signed-out"), false);
                st.bump();
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// Sign every session of someone else out (an administrator).
fn end_all_of(st: AppState, user: String) {
    spawn(async move {
        match users_api::end_sessions(st, &user).await {
            Ok(ended) => {
                st.notify(
                    t!("users-account-signed-out-everywhere", count = ended),
                    false,
                );
                st.bump();
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// End your own sessions after authenticating again. The dialog closes when it worked; ending
/// the session in use signs you out of the admin.
fn end_own(
    st: AppState,
    ask: Ask,
    proof: (String, String),
    (mut asking, mut error): (Signal<Option<Ask>>, Signal<Refused>),
) {
    spawn(async move {
        let (password, code) = (proof.0.as_str(), proof.1.as_str());
        let done = match &ask {
            Ask::One(id, _) => auth_api::session::end_session(st, id, (password, code))
                .await
                .map(|()| None),
            Ask::All(_) => auth_api::session::end_all_sessions(st, (password, code))
                .await
                .map(Some),
        };
        match (done, &ask) {
            // The number is the one the server ended, not the one the list showed.
            (Ok(Some(ended)), _) => {
                st.sign_out().await;
                st.notify(
                    t!("users-account-signed-out-everywhere", count = ended),
                    false,
                );
            }
            (Ok(None), Ask::One(_, true)) => st.sign_out().await,
            (Ok(None), _) => {
                asking.set(None);
                error.set(Refused::default());
                st.notify(t!("common-signed-out"), false);
                st.bump();
            }
            (Err(e), _) => error.set(e),
        }
    });
}

#[component]
fn Row(s: Session, user: Option<String>, asking: Signal<Option<Ask>>, read_only: bool) -> Element {
    let st = use_context::<AppState>();
    let mut asking = asking;
    let (id, current) = (s.id.clone(), s.current);
    let ip = s.ip_address.clone().unwrap_or_else(|| "unknown".into());
    let (device, created, active) = (s.device.clone(), when(&s.created), when(&s.last_active));
    let testid = format!("session-signout-{id}");
    rsx! {
        tr { "data-testid": "session-row", "data-current": "{current}",
            // Each value names its column, so a phone stacks the row as labelled lines (review of issue #109).
            td { "data-label": t!("users-account-device"),
                span { "{device}" if current { span { class: "badge accent", style: "margin-left:0.5rem", {t!("users-account-this-device")} } } } }
            td { "data-label": t!("common-ip-address"), "{ip}" }
            td { "data-label": t!("common-signed-in"), MomentText { first: created.clone() } }
            td { "data-label": t!("users-account-last-active"), MomentText { first: active.clone() } }
            if !read_only { td { class: "actions",
                button { class: "btn btn-default btn-sm", "data-testid": "{testid}", onclick: move |_| match &user {
                    Some(u) => end_other(st, u.clone(), id.clone()),
                    None => asking.set(Some(Ask::One(id.clone(), current))),
                }, {t!("common-sign-out")} }
            } }
        }
    }
}

/// The question before an administrator signs out every device of `user`.
#[component]
fn EndAll(user: Option<String>, confirm: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut confirm = confirm;
    rsx! {
        Confirm {
            title: t!("users-account-sign-out-everywhere-2"),
            text: t!("users-account-every-device-of-this-person"),
            confirm_label: t!("users-account-sign-out-everywhere"),
            on_confirm: move |_| {
                confirm.set(false);
                if let Some(u) = user.clone() { end_all_of(st, u) }
            },
            on_close: move |_| confirm.set(false),
        }
    }
}

/// The table of the sessions, or a line that says there are none.
#[component]
fn SessionsTable(
    rows: Vec<Session>,
    user: Option<String>,
    asking: Signal<Option<Ask>>,
    read_only: bool,
) -> Element {
    if rows.is_empty() {
        return rsx! { div { class: "empty", "data-testid": "sessions-empty", {t!("users-account-no-active-sessions")} } };
    }
    rsx! {
        div { class: "table-wrap",
            table { class: "table stack", "data-testid": "sessions-table",
                thead { tr { th { {t!("users-account-device")} } th { {t!("common-ip-address")} } th { {t!("common-signed-in")} } th { {t!("users-account-last-active")} } if !read_only { th {} } } }
                tbody { for s in rows { Row { key: "{s.id}", s: s.clone(), user: user.clone(), asking, read_only } } }
            }
        }
    }
}

/// The sessions of `who` (none: the person signed in), read again whenever something changes.
fn use_sessions(st: AppState, who: Option<String>) -> Resource<Result<Vec<Session>, String>> {
    use_resource(move || {
        let who = who.clone();
        async move {
            let _ = (st.version)();
            load(st, who).await
        }
    })
}

/// The sessions of `user` (none: the person signed in). `read_only`: the signed-in person may only read users, so there is no way to sign
/// a device out (issue #546).
#[component]
pub fn SessionsCard(
    user: Option<String>,
    #[props(default)] bare: bool,
    #[props(default)] read_only: bool,
) -> Element {
    let st = use_context::<AppState>();
    let mut confirm = use_signal(|| false);
    let mut asking = use_signal(|| None::<Ask>);
    let mut error = use_signal(Refused::default);
    let list = use_sessions(st, user.clone());
    let rows = match &*list.read() {
        None => return rsx! { div { class: "card", Loader {} } },
        Some(Err(e)) => return rsx! { div { class: "card", ErrorAlert { text: e.clone() } } },
        Some(Ok(r)) => r.clone(),
    };
    let (own, count) = (user.is_none(), rows.len());
    let two_factor = st.me.read().as_ref().is_some_and(|m| m.two_factor);
    let shell = if bare { "" } else { "card" };
    rsx! {
        div { class: "{shell}", "data-testid": "sessions-card",
            div { class: "row sessions-head",
                div {
                    h3 { class: "card-title", {t!("common-sessions")} }
                    div { class: "dimmed small", if own { {t!("users-account-where-you-are-signed-in")} } else { {t!("users-account-where-this-person-is-signed")} } }
                }
                if !read_only { button { class: "btn btn-danger btn-sm", "data-testid": "signout-everywhere", onclick: move |_| if own { asking.set(Some(Ask::All(count))) } else { confirm.set(true) }, {t!("users-account-sign-out-everywhere")} } }
            }
            SessionsTable { rows, user: user.clone(), asking, read_only }
        }
        if confirm() {
            EndAll { user: user.clone(), confirm }
        }
        if let Some(ask) = asking() {
            Reauth {
                title: if matches!(ask, Ask::All(_)) { t!("users-account-sign-out-everywhere-2") } else { t!("users-account-sign-out-this-device") },
                text: if let Ask::All(n) = ask { t!("users-account-sign-out-all-why", count = n) } else { t!("users-account-sign-out-device-what") },
                confirm_label: if matches!(ask, Ask::All(_)) { t!("users-account-sign-out-everywhere") } else { t!("common-sign-out") },
                two_factor,
                error,
                on_submit: move |proof| end_own(st, ask.clone(), proof, (asking, error)),
                on_close: move |_| { asking.set(None); error.set(Refused::default()); },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_in_the_language_of_the_admin() {
        assert_eq!(when("2026-11-25T10:05:00Z"), "25 Nov 2026 at 10:05 UTC");
        crate::i18n::set_language("ar");
        assert_eq!(when("2026-11-25T10:05:00Z"), "25 نوفمبر 2026 في 10:05 UTC");
        crate::i18n::set_language("en");
        assert_eq!(when(""), "");
        assert_eq!(when("soon"), "soon");
    }
}
