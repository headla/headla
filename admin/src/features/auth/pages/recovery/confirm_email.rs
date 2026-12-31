//! Confirming a new email address from the link sent to it (`link`). The change is applied
//! by a click on the button, not by opening the page, so a program that only previews links
//! (a mail scanner) cannot use the link up. It works once.

use super::link::{missing, use_link};
use super::Frame;
use crate::app::state::AppState;
use crate::features::auth::api as auth_api;
use crate::i18n::{isolate, t};
use crate::router::Route;
use dioxus::prelude::*;

/// The server's words for a link that does not work, made friendly.
fn friendly(message: String) -> String {
    if message.contains("token is not valid") {
        t!("auth-recovery-this-link-no-longer-works")
    } else {
        message
    }
}

#[component]
pub fn ConfirmEmailPage() -> Element {
    // A list of one: another link opened in this tab starts afresh.
    rsx! {
        for link in [use_link()] {
            ConfirmEmail { key: "{link.number}", secret: link.secret }
        }
    }
}

#[component]
fn ConfirmEmail(secret: String) -> Element {
    let st = use_context::<AppState>();
    let token = use_signal(|| secret);
    let mut new_email = use_signal(String::new);
    let mut error = use_signal(|| missing(&token.peek()).unwrap_or_default());
    let mut busy = use_signal(|| false);
    let confirm = move |_| {
        if busy() {
            return;
        }
        if let Some(p) = missing(&token.peek()) {
            return error.set(p);
        }
        busy.set(true);
        error.set(String::new());
        spawn(async move {
            match auth_api::session::confirm_email(st, &token.peek()).await {
                Ok(email) => new_email.set(email),
                Err(e) => error.set(friendly(e)),
            }
            busy.set(false);
        });
    };
    rsx! {
        Frame {
            testid: "confirm-email-page",
            title: t!("auth-recovery-confirm-your-new-email-address"),
            subtitle: t!("auth-recovery-use-button-to-finish-change"),
            if !new_email().is_empty() {
                div { class: "alert accent", "data-testid": "email-confirmed", div { {t!("auth-recovery-your-email-address-is-now", new_email = isolate(&new_email()))} } }
                button { class: "btn btn-filled btn-block btn-lg", "data-testid": "go-to-sign-in", onclick: move |_| st.replace(Route::Home), {t!("common-go-to-sign-in")} }
            } else {
                if !error().is_empty() {
                    div { class: "auth-error", role: "alert", "data-testid": "confirm-email-error", "{error}" }
                }
                button { class: "btn btn-filled btn-block btn-lg", "data-testid": "confirm-email-submit", disabled: busy(), onclick: confirm,
                    if busy() { span { class: "spinner" } {t!("auth-recovery-confirming")} } else { {t!("auth-recovery-confirm-new-address")} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_link_is_explained_kindly() {
        assert!(friendly("The token is not valid.".into()).starts_with("This link no longer works"));
        assert_eq!(friendly("Something else.".into()), "Something else.");
    }
}
