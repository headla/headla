//! Two-factor sign-in on your account page: set it up with an authenticator app (a QR code
//! and a typed key), confirm with a code, keep the recovery codes (shown once), and later
//! make new ones or turn it off (both ask for the password and a code).

mod codes;
mod manage;
mod setup;

use crate::app::state::AppState;
use crate::components::ErrorAlert;
use crate::components::Loader;
use crate::features::auth::api as auth_api;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::auth::Enrollment;

/// Which step of the setup the card is on.
#[derive(Clone, PartialEq)]
pub(super) enum Phase {
    /// Nothing under way: the status decides what is shown.
    Idle,
    /// The secret was made: its QR code and key, waiting for a code.
    Setup(Enrollment),
    /// Turned on: the recovery codes, shown once.
    Codes(Vec<String>),
}

#[component]
pub fn TwoFactorCard() -> Element {
    let st = use_context::<AppState>();
    let phase = use_signal(|| Phase::Idle);
    // Leaving the page before the setup ends drops the wish to require two-factor sign-in of administrators afterwards (#1513).
    use_drop(move || {
        let mut offer = st.two_factor_offer;
        offer.set(false);
    });
    let status = use_resource(move || async move {
        let _ = (st.version)();
        auth_api::session::two_factor(st).await
    });
    let body = match (&*status.read(), phase()) {
        (_, Phase::Codes(list)) => rsx! { codes::RecoveryCodes { codes: list, phase } },
        (_, Phase::Setup(data)) => rsx! { setup::Confirm { data, phase } },
        (None, _) => rsx! { Loader {} },
        (Some(Err(e)), _) => rsx! { ErrorAlert { text: e.clone() } },
        (Some(Ok(s)), _) if s.enabled => {
            rsx! { manage::Manage { status: s.clone(), phase } }
        }
        (Some(Ok(_)), _) => rsx! { setup::Start { phase } },
    };
    let on = match &*status.read() {
        Some(Ok(s)) => Some(s.enabled),
        _ => None,
    };
    rsx! {
        div { class: "card", "data-testid": "two-factor-card",
            // The state stands beside the heading, on its line (issue #341).
            div { class: "row card-title-row",
                h3 { class: "card-title", {t!("users-account-two-factor-sign-in")} }
                match on {
                    Some(true) => rsx! { span { class: "badge green", "data-testid": "two-factor-state", {t!("users-account-on")} } },
                    Some(false) => rsx! { span { class: "badge", "data-testid": "two-factor-state", {t!("users-account-off")} } },
                    None => rsx! {},
                }
            }
            {body}
        }
    }
}
