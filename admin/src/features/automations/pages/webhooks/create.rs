//! The "New webhook" dialog. After the webhook is made the same dialog shows its key once; closing it reloads the list.

use crate::app::state::AppState;
use crate::components::{ErrorAlert, Modal};
use crate::features::automations::api as automations_api;
use crate::features::automations::form::{Draft, Fields, Secret};
use crate::i18n::t;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;

#[component]
pub fn NewWebhookModal(open: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let draft = use_signal(Draft::default);
    let mut error = use_signal(String::new);
    let secret = use_signal(|| None::<String>);
    let mut close = move || {
        open.set(false);
        if secret.peek().is_some() {
            st.bump();
        }
    };
    let create = move |_| {
        error.set(String::new());
        dioxus::core::spawn_forever(async move {
            let body = draft.peek().body();
            match automations_api::create(st, &body).await {
                Ok(made) => set_if_alive(secret, made.secret),
                Err(e) => set_if_alive(error, e),
            };
        });
    };
    rsx! {
        Modal { title: t!("automations-webhooks-new-webhook"), on_close: move |_| close(), testid: "webhook-modal",
            if let Some(s) = secret() {
                Secret { secret: s }
                div { class: "modal-foot",
                    button { class: "btn btn-filled", r#type: "button", "data-testid": "webhook-done", onclick: move |_| close(), {t!("common-done")} }
                }
            } else {
                if !error().is_empty() { ErrorAlert { text: error() } }
                Fields { draft }
                div { class: "modal-foot",
                    button { class: "btn btn-default", r#type: "button", onclick: move |_| close(), {t!("common-cancel")} }
                    button { class: "btn btn-filled", r#type: "button", "data-testid": "webhook-create", onclick: create, {t!("automations-webhooks-create-webhook")} }
                }
            }
        }
    }
}
