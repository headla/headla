//! "I forgot my password": an email address, and one answer for every address.

use super::Frame;
use crate::app::state::AppState;
use crate::components::TextField;
use crate::features::auth::api as auth_api;
use crate::i18n::t;
use crate::router::Route;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;

#[component]
pub fn ForgotPage() -> Element {
    let st = use_context::<AppState>();
    let mut email = use_signal(String::new);
    let answer = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut send = move || {
        if busy() || email().trim().is_empty() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let address = email();
        dioxus::core::spawn_forever(async move {
            match auth_api::session::forgot(st, &address).await {
                Ok(message) => set_if_alive(answer, message),
                Err(e) => set_if_alive(error, e),
            };
            set_if_alive(busy, false);
        });
    };
    rsx! {
        Frame {
            testid: "forgot-page",
            title: t!("auth-recovery-forgot-your-password"),
            subtitle: t!("auth-recovery-enter-your-email-address-and"),
            if answer().is_empty() {
                div { onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { send() }, class: "stack",
                    TextField { label: t!("common-email"), value: email(), kind: "email", placeholder: "you@example.com", testid: "forgot-email", oninput: move |v| email.set(v) }
                    if !error().is_empty() {
                        div { class: "auth-error", role: "alert", "data-testid": "forgot-error", "{error}" }
                    }
                    button { class: "btn btn-filled btn-block btn-lg", "data-testid": "forgot-submit", disabled: busy(), onclick: move |_| send(),
                        if busy() { span { class: "spinner" } {t!("auth-recovery-sending")} } else { {t!("auth-recovery-send-link")} }
                    }
                }
            } else {
                div { class: "alert accent", "data-testid": "forgot-answer", div { "{answer}" } }
            }
            button { class: "btn btn-default btn-block", "data-testid": "back-to-sign-in", onclick: move |_| st.replace(Route::Home), {t!("auth-recovery-back-to-sign-in")} }
        }
    }
}
