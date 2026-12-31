//! What the sign-in page shows when the browser comes back from a provider (issue #127): why it did not work, or, for an account that
//! needs a code of the second factor, the box for the code (the ticket of the provider sign-in waits for it, once and for a few minutes).

use crate::api::{panel_refusal, Refused};
use crate::app::state::AppState;
use crate::components::CodeField;
use crate::features::auth::api::providers;
use crate::i18n::t;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_wire::providers::NO_ADMIN;

/// The sentence for a flow that ended with `code` (`no_admin`: the account may not use the admin, the sentence the password form says
/// too; `refused`: this way in is closed to the person, with what to do; anything else: it did not finish).
pub fn reason(code: &str) -> String {
    match code {
        NO_ADMIN => panel_refusal::message(),
        "refused" => t!("auth-providers-refused"),
        _ => t!("auth-providers-failed"),
    }
}

/// The sentence for a person who is already signed in and comes back from linking a provider or proving who they are: `refused`
/// there means the provider account is linked to someone else or is not the linked one, never that they may not use the admin
/// (`no_admin` says that, for another account that was signed in with beside this session).
pub fn link_reason(code: &str) -> String {
    match code {
        NO_ADMIN => panel_refusal::message(),
        "refused" => t!("auth-providers-link-refused"),
        _ => t!("auth-providers-failed"),
    }
}

/// The alert of a flow that did not finish.
#[component]
pub fn ProviderError(code: String) -> Element {
    rsx! {
        div { class: "auth-error", role: "alert", "data-testid": "provider-return-error", {reason(&code)} }
    }
}

/// The code of the second factor, asked for after a provider's sign-in.
#[component]
pub fn PendingCode(ticket: String) -> Element {
    let st = use_context::<AppState>();
    let mut code = use_signal(String::new);
    let mut error = use_signal(String::new);
    // Is the code itself wrong? A person who may not use the admin typed the right one.
    let wrong = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let go = use_callback(move |()| {
        if busy() || code().trim().is_empty() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let (ticket, typed) = (ticket.clone(), code());
        dioxus::core::spawn_forever(async move {
            let done = match providers::finish_pending(&ticket, &typed).await {
                Ok(session) => st.adopt(session).await.map_err(Refused::plain),
                Err(e) => Err(e),
            };
            if let Err(e) = done {
                set_if_alive(wrong, panel_refusal::typed_wrong(&e.code));
                set_if_alive(error, e.message);
                set_if_alive(busy, false);
            }
        });
    });
    rsx! {
        div {
            class: "stack",
            "data-testid": "provider-pending",
            onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { go(()) },
            p { class: "dimmed", style: "margin:0", {t!("auth-providers-pending-text")} }
            CodeField {
                label: t!("auth-login-otp-label"),
                value: code(),
                recovery: true,
                testid: "login-otp",
                invalid: wrong() && !error().is_empty(),
                onchange: move |v: String| code.set(v),
            }
            if !error().is_empty() {
                div { class: "auth-error", role: "alert", "data-testid": "login-error", "{error}" }
            }
            button {
                class: "btn btn-filled btn-block btn-lg",
                r#type: "button",
                "data-testid": "provider-pending-submit",
                disabled: busy(),
                onclick: move |_| go(()),
                {t!("auth-providers-pending-continue")}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::typed::Refusal;

    /// The closest test is `the_address_says_how_the_flow_ended` (`landing.rs`); it reads the address only and shows no words, so it
    /// cannot be extended to the sentence the sign-in page says.
    #[test]
    fn the_sign_in_page_shows_the_refusal() {
        let said = t!("auth-panel-refused");
        assert_eq!(said, "This account may not use the admin.");
        let forbidden = Refusal {
            code: "PERMISSION_DENIED".into(),
            message: "This account may not use the admin.".into(),
        };
        assert_eq!(
            panel_refusal::login_error(&forbidden),
            said,
            "the password form says it"
        );
        assert_eq!(
            reason("no_admin"),
            said,
            "a provider's refusal says the same"
        );
        assert_eq!(
            reason("refused"),
            t!("auth-providers-refused"),
            "any other refusal keeps its advice (issue #1334)"
        );
        assert!(reason("refused").contains("Ask an administrator for an invitation"));
        assert_eq!(reason("failed"), t!("auth-providers-failed"));
        let wrong = Refusal {
            code: "INVALID_CREDENTIALS".into(),
            message: "Wrong email or password.".into(),
        };
        assert_eq!(
            panel_refusal::login_error(&wrong),
            "Wrong email or password."
        );
        let elsewhere = Refusal {
            code: "PERMISSION_DENIED".into(),
            message: "Your role can't be used from this address.".into(),
        };
        assert_eq!(
            panel_refusal::login_error(&elsewhere),
            "Your role can't be used from this address.",
            "another 403 keeps the server's reason"
        );
        assert!(!panel_refusal::is_refusal(
            &elsewhere.code,
            &elsewhere.message
        ));
    }

    /// The closest test is `the_sign_in_page_shows_the_refusal`; it cannot be extended, because it checks the sign-in page, and this is
    /// the toast of a person who is already signed in.
    #[test]
    fn a_signed_in_person_is_not_told_the_account_may_not_use_the_admin() {
        assert_eq!(link_reason("refused"), t!("auth-providers-link-refused"));
        assert_ne!(link_reason("refused"), t!("auth-panel-refused"));
        assert_eq!(link_reason("failed"), t!("auth-providers-failed"));
        assert_eq!(
            link_reason("no_admin"),
            t!("auth-panel-refused"),
            "another account, signed in with a provider beside this session, was refused by its switch"
        );
    }

    /// The closest test is `the_sign_in_page_shows_the_refusal`; it cannot be extended, because it calls no request, and this sends the
    /// code of a provider sign-in to `/auth/pending`, which refuses a person without panel access too.
    #[test]
    fn a_code_that_ends_in_the_refusal_says_it_in_the_language_of_the_admin() {
        let said = |detail: &'static str| {
            crate::api::fake::run(|_| {
                crate::api::fake::answer(
                    403,
                    serde_json::json!({"code": "PERMISSION_DENIED", "detail": detail}),
                );
                async {
                    let refused = providers::finish_pending("ticket", "123456").await.err();
                    refused.map(|r| (r.message, r.code == panel_refusal::FORBIDDEN))
                }
            })
            .flatten()
        };
        assert_eq!(
            said("This account may not use the admin."),
            Some((t!("auth-panel-refused"), true)),
            "the code was right, so its boxes are not marked"
        );
        assert_eq!(
            said("Your role can't be used from this address."),
            Some(("Your role can't be used from this address.".into(), true))
        );
    }
}
