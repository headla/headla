//! Two-factor sign-in is on: how many recovery codes are left, new codes, turning it off.
//! Both actions ask for the password and a code (an authenticator or recovery code).

use super::Phase;
use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::{use_announce_refusals, Checkbox, CodeField, TextField};
use crate::features::auth::api as auth_api;
use crate::features::auth::{place_of, shown, Place};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::auth::TwoFactorStatus;

/// The password and the code as typed, and the last refusal.
type Boxes = (Signal<String>, Signal<String>, Signal<Refused>);

#[component]
pub fn Manage(status: TwoFactorStatus, phase: Signal<Phase>) -> Element {
    let st = use_context::<AppState>();
    let mut password = use_signal(String::new);
    let mut code = use_signal(String::new);
    // Offered for new recovery codes only: turning it on or off always ends the other sessions (#781).
    let mut others = use_signal(|| true);
    let (left, required) = (status.recovery_codes_left, status.required);
    // What the server refused with the last answer: it marks the field it names and is said once, here (not by the fields).
    let error = use_signal(Refused::default);
    use_announce_refusals(move || shown(&error.read()));
    let (place, message) = (place_of(&error.read()), shown(&error.read()));
    let renew = move |_| renew_codes(st, phase, (password, code, error), others());
    let off = move |_| turn_off(st, (password, code, error));
    // The two buttons are as wide as each other (issue #1061); on a phone they are as wide as "Change password" above them.
    let wide = crate::platform::media::use_min_width(601);
    let width_kind = if *wide.read() {
        "tf-action"
    } else {
        "account-wide"
    };
    rsx! {
        p { class: "dimmed", style: "margin-top:0", {t!("users-account-recovery-codes-left", left = left)} }
        if required {
            p { class: "dimmed", {t!("users-account-role-of-yours-requires-it")} }
        }
        // Side by side, both fields have a help line, so their labels, help lines and boxes start on the same lines (issue #791).
        div { class: "grid-2 tf-fields", style: "margin-top:0.75rem",
            TextField { label: t!("common-password"), value: password(), kind: "password", testid: "tf-password", description: t!("users-account-password-you-sign-in-with"), error: if place == Place::Password { message.clone() } else { String::new() }, oninput: move |v| password.set(v) }
            CodeField { label: t!("common-code"), value: code(), testid: "tf-code", description: t!("users-account-from-app-or-recovery-code"), recovery: true, invalid: place == Place::Code, onchange: move |v| code.set(v) }
        }
        if place == Place::Code {
            div { class: "error-text", "data-testid": "tf-code-error", "{message}" }
        }
        if place == Place::General && !message.is_empty() {
            div { class: "error-text", "data-testid": "tf-error", "{message}" }
        }
        // The box changes only "Make new recovery codes"; both buttons share one row, and the line under it names "Turn off" (#791).
        div { class: "stack tf-actions",
            Checkbox { label: t!("common-also-sign-out-my-other"), checked: others(), testid: "tf-end-others", onchange: move |on: bool| others.set(on) }
            div { class: "row",
                button { class: "btn btn-default", "data-testid": "tf-new-codes", "data-same-width": width_kind, onclick: renew, {t!("users-account-make-new-recovery-codes")} }
                if !required {
                    button { class: "btn btn-danger", "data-testid": "tf-disable", "data-same-width": width_kind, onclick: off, {t!("users-account-turn-off")} }
                }
            }
            if !required {
                p { class: "dimmed", style: "margin:0", "data-testid": "tf-disable-note", {t!("users-account-turn-off-signs-out")} }
            }
        }
    }
}

fn renew_codes(st: AppState, phase: Signal<Phase>, boxes: Boxes, others: bool) {
    let (password, code, mut error) = boxes;
    let mut phase = phase;
    spawn(async move {
        let (pw, typed) = (password.peek().clone(), code.peek().clone());
        match auth_api::session::two_factor_codes(st, (&pw, &typed), others).await {
            Ok(codes) => phase.set(Phase::Codes(codes)),
            Err(e) => error.set(e),
        }
    });
}

fn turn_off(st: AppState, boxes: Boxes) {
    let (mut password, mut code, mut error) = boxes;
    spawn(async move {
        let (pw, typed) = (password.peek().clone(), code.peek().clone());
        match auth_api::session::two_factor_disable(st, (&pw, &typed)).await {
            Ok(()) => {
                password.set(String::new());
                code.set(String::new());
                error.set(Refused::default());
                st.notify(t!("users-account-two-factor-sign-in-is-3"), false);
                st.bump();
            }
            Err(e) => error.set(e),
        }
    });
}
