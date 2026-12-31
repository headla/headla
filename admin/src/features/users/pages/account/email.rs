//! Change your email address: the new address, your password again (and a code when two-factor
//! sign-in is on). The change stays pending: a link goes to the new address, a notice to the old
//! one, and the address changes when the link is used (OWASP Authentication Cheat Sheet,
//! "Changing A User's Registered Email Address").

use crate::app::state::AppState;
use crate::components::{CodeField, TextField};
use crate::features::auth::api as auth_api;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// What is wrong with the boxes, if anything.
pub fn problem(new_email: &str, password: &str, code: &str, two_factor: bool) -> Option<String> {
    if !new_email.contains('@') {
        Some(t!("users-account-enter-new-email-address"))
    } else if password.is_empty() {
        Some(t!("users-account-enter-your-password"))
    } else if two_factor && code.trim().is_empty() {
        Some(t!("users-account-enter-code-from-your-authenticator"))
    } else {
        None
    }
}

/// Ask for the change; `pending` shows which address the confirmation went to.
fn ask(
    st: AppState,
    boxes: (Signal<String>, Signal<String>, Signal<String>),
    mut pending: Signal<String>,
    two_factor: bool,
) {
    let (mut new_email, mut password, mut code) = boxes;
    if let Some(p) = problem(&new_email(), &password(), &code(), two_factor) {
        return st.notify(p, true);
    }
    spawn(async move {
        let proof = (password.peek().clone(), code.peek().clone());
        let to = new_email.peek().clone();
        match auth_api::session::change_email(st, &to, (&proof.0, &proof.1)).await {
            Ok(to) => {
                pending.set(to);
                for b in [&mut new_email, &mut password, &mut code] {
                    b.set(String::new());
                }
            }
            Err(e) => st.notify(e, true),
        }
    });
}

#[component]
pub fn EmailCard() -> Element {
    let st = use_context::<AppState>();
    let new_email = use_signal(String::new);
    let password = use_signal(String::new);
    let code = use_signal(String::new);
    let pending = use_signal(String::new);
    let (current, two_factor, mail_ready) = {
        let me = st.me.read();
        let m = me.as_ref();
        (
            m.map(|m| m.user.address().to_string()).unwrap_or_default(),
            m.is_some_and(|m| m.two_factor),
            m.is_some_and(|m| m.mail_ready),
        )
    };
    let (mut new_email_w, mut password_w, mut code_w) = (new_email, password, code);
    rsx! {
        div { class: "card", "data-testid": "email-card",
            h3 { class: "card-title", {t!("users-account-email-address")} }
            p { class: "dimmed", style: "margin-top:0",
                {t!("users-account-your-address-is-to-change", current = isolate(&current))}
            }
            if !mail_ready {
                div { class: "alert orange", "data-testid": "email-not-ready",
                    div { {t!("users-account-email-is-not-set-up")} }
                }
            }
            if !pending().is_empty() {
                div { class: "alert accent", "data-testid": "email-pending",
                    div { {t!("users-account-we-sent-link-to-your", pending = isolate(&pending()))} }
                }
            }
            div { class: "grid-2",
                TextField { label: t!("users-account-new-email-address"), value: new_email(), kind: "email", testid: "new-email", oninput: move |v| new_email_w.set(v) }
                TextField { label: t!("common-your-password"), value: password(), kind: "password", testid: "email-password", oninput: move |v| password_w.set(v) }
                if two_factor {
                    CodeField { label: t!("users-account-code-from-your-authenticator-app"), value: code(), testid: "email-code", onchange: move |v| code_w.set(v) }
                }
            }
            div { class: "row end card-actions",
                button { class: "btn btn-filled", "data-testid": "change-email", disabled: !mail_ready, onclick: move |_| ask(st, (new_email, password, code), pending, two_factor), {t!("users-account-send-confirmation")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boxes_are_checked_before_anything_is_sent() {
        assert!(problem("nobody", "pw", "", false).is_some());
        assert!(problem("a@b.co", "", "", false).is_some());
        assert_eq!(problem("a@b.co", "pw", "", false), None);
        assert!(
            problem("a@b.co", "pw", " ", true).is_some(),
            "a code is asked for"
        );
        assert_eq!(problem("a@b.co", "pw", "123456", true), None);
    }
}
