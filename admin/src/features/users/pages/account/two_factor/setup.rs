//! Starting the setup, and confirming it with a code from the authenticator app.

use super::Phase;
use crate::app::state::AppState;
use crate::components::CodeField;
use crate::features::auth::api as auth_api;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::auth::Enrollment;

/// Not on yet: explain it and start the setup.
#[component]
pub fn Start(phase: Signal<Phase>) -> Element {
    let st = use_context::<AppState>();
    let mut phase = phase;
    let begin = move |_| {
        spawn(async move {
            match auth_api::session::two_factor_setup(st).await {
                Ok(data) => phase.set(Phase::Setup(data)),
                Err(e) => st.notify(e, true),
            }
        });
    };
    rsx! {
        p { class: "dimmed", style: "margin-top:0", {t!("users-account-ask-for-code-from-authenticator")} }
        button { class: "btn btn-filled", "data-testid": "twofactor-setup", onclick: begin, {t!("users-account-set-up-two-factor-sign")} }
    }
}

/// Show the QR code and key, and ask for the first code.
#[component]
pub fn Confirm(data: Enrollment, phase: Signal<Phase>) -> Element {
    let st = use_context::<AppState>();
    let mut phase = phase;
    let mut code = use_signal(String::new);
    let (svg, secret) = (data.qr_svg.clone(), data.secret.clone());
    let enable = move |_| {
        spawn(async move {
            match auth_api::session::two_factor_enable(st, &code.peek()).await {
                Ok(codes) => {
                    phase.set(Phase::Codes(codes));
                    st.bump();
                }
                Err(e) => st.notify(e, true),
            }
        });
    };
    rsx! {
        p { class: "dimmed", style: "margin-top:0", {t!("users-two-factor-scan-qr")} }
        div { class: "row", style: "align-items:flex-start;gap:1.5rem",
            div { class: "qr", "data-testid": "twofactor-qr", dangerous_inner_html: "{svg}" }
            div { class: "stack stack-min",
                div {
                    div { class: "label", {t!("users-account-key")} }
                    div { class: "code-block", tabindex: "0", style: "margin:0.25rem 0 0", "data-testid": "twofactor-secret", "{secret}" }
                }
                p { class: "dimmed", style: "margin:0", {t!("users-two-factor-enter-code")} }
                CodeField { label: t!("common-code"), value: code(), testid: "twofactor-code", onchange: move |v| code.set(v) }
                p { class: "dimmed", style: "margin:0", "data-testid": "twofactor-others-note", {t!("users-account-other-sessions-signed-out")} }
                div { class: "row",
                    button { class: "btn btn-filled", "data-testid": "twofactor-enable", onclick: enable, {t!("users-account-turn-on")} }
                    button { class: "btn btn-default", onclick: move |_| phase.set(Phase::Idle), {t!("common-cancel")} }
                }
            }
        }
    }
}
