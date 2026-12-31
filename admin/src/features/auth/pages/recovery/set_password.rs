//! Choosing a password from an emailed link (an invite, or "I forgot my password").
//! The link's secret is in the fragment of the address (`link`); it works once.

use super::link::{missing, use_link};
use super::Frame;
use crate::{
    app::state::AppState, components::TextField, features::auth::api as auth_api, i18n::t,
    router::Route, util::late::set_if_alive,
};
use dioxus::prelude::*;

/// What is wrong with the two passwords typed, if anything.
pub fn problem(password: &str, again: &str) -> Option<String> {
    // The server decides the length for this person (15, or 12 with two-factor sign-in); the
    // lowest is checked here so a link is not spent on a password that is too short anyway.
    if password.chars().count() < 12 {
        Some(t!("auth-recovery-use-at-least-12-characters"))
    } else if password != again {
        Some(t!("common-two-passwords-don-t-match"))
    } else {
        None
    }
}

/// The server's words for a link that does not work, made friendly.
fn friendly(message: String) -> String {
    if message.contains("token is not valid") {
        t!("auth-recovery-this-link-no-longer-works-2")
    } else {
        message
    }
}

/// Send the new password; the result goes to `done` or `error`.
fn submit(
    st: AppState,
    token: String,
    password: Signal<String>,
    (done, error, busy): (Signal<bool>, Signal<String>, Signal<bool>),
) {
    let password = password.peek().clone();
    dioxus::core::spawn_forever(async move {
        match auth_api::session::set_password(st, &token, &password).await {
            Ok(()) => set_if_alive(done, true),
            Err(e) => set_if_alive(error, friendly(e)),
        };
        set_if_alive(busy, false);
    });
}

#[component]
pub fn SetPasswordPage() -> Element {
    // A list of one: another link opened in this tab starts with a fresh form.
    rsx! {
        for link in [use_link()] {
            SetPasswordForm { key: "{link.number}", secret: link.secret }
        }
    }
}

#[component]
fn SetPasswordForm(secret: String) -> Element {
    let st = use_context::<AppState>();
    let token = use_signal(|| secret);
    let mut password = use_signal(String::new);
    let mut again = use_signal(String::new);
    let mut error = use_signal(|| missing(&token.peek()).unwrap_or_default());
    let done = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut save = move || {
        if busy() {
            return;
        }
        if let Some(p) = missing(&token.peek()).or_else(|| problem(&password(), &again())) {
            return error.set(p);
        }
        busy.set(true);
        error.set(String::new());
        submit(st, token.peek().clone(), password, (done, error, busy));
    };
    rsx! {
        Frame {
            testid: "set-password-page",
            title: t!("common-choose-password"),
            subtitle: t!("auth-recovery-use-it-to-sign-in"),
            if done() {
                div { class: "alert accent", "data-testid": "password-set", div { {t!("auth-recovery-your-password-is-set-you")} } }
                button { class: "btn btn-filled btn-block btn-lg", "data-testid": "go-to-sign-in", onclick: move |_| st.replace(Route::Home), {t!("common-go-to-sign-in")} }
            } else {
                div { onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { save() }, class: "stack",
                    TextField { label: t!("common-new-password"), value: password(), kind: "password", description: t!("auth-recovery-at-least-15-characters-12"), testid: "new-password", oninput: move |v| password.set(v) }
                    TextField { label: t!("auth-recovery-repeat-password"), value: again(), kind: "password", testid: "repeat-password", oninput: move |v| again.set(v) }
                    if !error().is_empty() {
                        div { class: "auth-error", role: "alert", "data-testid": "set-password-error", "{error}" }
                    }
                    button { class: "btn btn-filled btn-block btn-lg", "data-testid": "set-password-submit", disabled: busy(), onclick: move |_| save(),
                        if busy() { span { class: "spinner" } {t!("auth-recovery-saving")} } else { {t!("auth-recovery-set-password")} }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passwords_are_checked_before_the_link_is_used() {
        assert_eq!(
            problem("short", "short").as_deref(),
            Some("Use at least 12 characters (15 unless you use two-factor sign-in).")
        );
        assert_eq!(
            problem("long enough 1", "different one 2").as_deref(),
            Some("The two passwords don't match.")
        );
        assert_eq!(problem("long enough 1", "long enough 1"), None);
    }

    #[test]
    fn a_dead_link_is_explained_kindly() {
        assert!(friendly("The token is not valid.".into()).starts_with("This link no longer works"));
        assert_eq!(
            friendly("Use at least 12 characters.".into()),
            "Use at least 12 characters."
        );
    }
}
