//! A dialog that asks the signed-in person to prove who they are again before a sensitive step
//! (ending their sessions): their password, or a code of their authenticator app when
//! two-factor sign-in is on (OWASP Authentication Cheat Sheet, "Require Re-authentication for
//! Sensitive Features"; ASVS 5.0.0 V7.5.2). The dialog stays open with the server's message when
//! the answer is wrong; the page closes it when the step worked.

use crate::api::Refused;
use crate::components::{use_announce_refusals, CodeField, Modal, TextField};
use crate::i18n::t;
use dioxus::prelude::*;

/// Where the dialog shows a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Password,
    Code,
    /// The refusal names no field of this dialog (network, rate limit, lockout, server fault).
    General,
}

/// The first field error that names the password or the code decides; anything else is general.
pub fn place_of(refused: &Refused) -> Place {
    let named = refused.fields.iter().find_map(|f| named(&f.field));
    named.unwrap_or(Place::General)
}

fn named(field: &str) -> Option<Place> {
    match field {
        "password" => Some(Place::Password),
        "code" => Some(Place::Code),
        _ => None,
    }
}

/// The sentence to show: the one of the field error that decides the place, else the first field error, else the message of the refusal.
pub fn shown(refused: &Refused) -> String {
    let field = refused.fields.iter().find(|f| named(&f.field).is_some());
    match field.or(refused.fields.first()) {
        Some(f) if !f.message.is_empty() => f.message.clone(),
        _ => refused.message.clone(),
    }
}

/// What the dialog says: the caller's `text` (what the step does), then what to enter. The dialog owns the second sentence, so it
/// names the code exactly when the code field shows (issue #791).
pub fn said(text: &str, two_factor: bool) -> String {
    let ask = if two_factor {
        t!("auth-reauth-ask-password-or-code")
    } else {
        t!("auth-reauth-ask-password")
    };
    format!("{text} {ask}")
}

#[component]
pub fn Reauth(
    title: String,
    /// What the step does. The dialog adds what to enter (the password, or a code too).
    text: String,
    confirm_label: String,
    /// Two-factor sign-in is on: a code can be given instead of the password.
    two_factor: bool,
    /// What the server refused with the last answer (nothing at first). Each write is one refusal, said once.
    error: Signal<Refused>,
    /// The step cannot be undone (ending sessions, unlinking): the button is red. Off for a step that adds something.
    #[props(default = true)]
    danger: bool,
    /// (password, code) as typed.
    on_submit: EventHandler<(String, String)>,
    on_close: EventHandler<()>,
) -> Element {
    let mut password = use_signal(String::new);
    let mut code = use_signal(String::new);
    // The error belongs to the field the server names; an error without a field is general.
    let (place, message) = (place_of(&error.read()), shown(&error.read()));
    use_announce_refusals(move || shown(&error.read()));
    let go = move || on_submit.call((password.peek().clone(), code.peek().clone()));
    let text = said(&text, two_factor);
    rsx! {
        Modal { title, on_close, testid: "reauth-modal", centered: true,
            div { onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { go() }, class: "stack",
                p { style: "margin:0", "{text}" }
                TextField {
                    label: t!("common-your-password"), placeholder: t!("auth-reauth-password-hint"), value: password(), kind: "password", testid: "reauth-password", error: if place == Place::Password { message.clone() } else { String::new() },
                    oninput: move |v| password.set(v),
                }
                if two_factor {
                    CodeField {
                        label: t!("auth-reauth-or-code-from-your-authenticator"), value: code(), testid: "reauth-code",
                        recovery: true, invalid: place == Place::Code, onchange: move |v| code.set(v),
                    }
                    if place == Place::Code {
                        div { class: "auth-error", "data-testid": "reauth-code-error", "{message}" }
                    }
                }
            }
            if place == Place::General && !message.is_empty() {
                div { class: "auth-error", "data-testid": "reauth-error", "{message}" }
            }
            div { class: "modal-foot equal",
                button { class: "btn btn-default", onclick: move |_| on_close.call(()), {t!("common-cancel")} }
                button { class: if danger { "btn btn-danger-filled" } else { "btn btn-filled" }, "data-testid": "reauth-confirm", onclick: move |_| go(), "{confirm_label}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::FieldProblem;

    fn on(field: &str) -> Refused {
        Refused {
            fields: vec![FieldProblem {
                field: field.into(),
                reason: "INVALID_VALUE".into(),
                message: "wrong".into(),
            }],
            ..Refused::plain("wrong")
        }
    }

    #[test]
    fn place_of_follows_the_server_field() {
        assert_eq!(place_of(&on("password")), Place::Password);
        assert_eq!(place_of(&on("code")), Place::Code);
        assert_eq!(place_of(&on("other")), Place::General);
        assert_eq!(place_of(&Refused::plain("offline")), Place::General);
        // The first error that names the password or the code decides, not the first error.
        let mut mixed = on("other");
        mixed.fields.push(on("code").fields.remove(0));
        assert_eq!(place_of(&mixed), Place::Code);
        assert_eq!(shown(&mixed), "wrong");
        assert_eq!(shown(&on("code")), "wrong");
        assert_eq!(shown(&Refused::plain("offline")), "offline");
    }

    // Issue #791: the dialog itself says what to enter, so no caller can ask for "your password" while the code field shows.
    // Extends the caller test the branch had (`the_reset_text_mentions_the_code_only_when_the_administrator_has_a_second_factor`).
    #[test]
    fn the_dialog_names_the_code_only_when_a_code_can_be_given() {
        let with = said("They are signed out everywhere.", true);
        let without = said("They are signed out everywhere.", false);
        assert_eq!(
            with,
            "They are signed out everywhere. Enter your password, or a code from your authenticator app, to confirm it's you."
        );
        assert_eq!(
            without,
            "They are signed out everywhere. Enter your password to confirm it's you."
        );
    }
}
