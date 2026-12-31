//! One webhook: its form (name, address, events, collections, on/off), Save, "Send test" (a signed delivery now, with the answer of the
//! receiver shown at once), a new key (shown once), Delete, and the latest deliveries with their status.

mod actions;
mod deliveries;

use crate::app::state::AppState;
use crate::components::{Breadcrumbs, Crumb, ErrorAlert, Loader, PageHead};
use crate::features::automations::api as automations_api;
use crate::features::automations::form::{Draft, Fields, Secret};
use crate::features::automations::Route as Automations;
use crate::i18n::t;
use crate::router::Route;
use deliveries::Deliveries;
use dioxus::prelude::*;
use headla_wire::automations::Webhook;

/// What the actions of the page say back: an error, the answer to a test, the new key.
#[derive(Clone, Copy, PartialEq)]
pub struct Said {
    pub error: Signal<String>,
    pub tested: Signal<Option<(bool, String)>>,
    pub secret: Signal<Option<String>>,
}

#[component]
pub fn WebhookPage(id: String) -> Element {
    let st = use_context::<AppState>();
    let key = id.clone();
    let data = use_resource(move || {
        let id = key.clone();
        async move {
            let _ = (st.version)();
            let hook = automations_api::one(st, &id).await?;
            let list = automations_api::deliveries(st, &id).await?;
            Ok::<_, String>((hook, list))
        }
    });
    let loaded = data.read().clone();
    match loaded {
        None => rsx! { Loader {} },
        Some(Err(e)) => rsx! { ErrorAlert { text: e } },
        Some(Ok((hook, list))) => rsx! { Detail { key: "{hook.id}", hook, list } },
    }
}

#[component]
fn Detail(hook: Webhook, list: Vec<headla_wire::automations::Delivery>) -> Element {
    let st = use_context::<AppState>();
    let draft = use_signal(|| Draft::of(&hook));
    let said = Said {
        error: use_signal(String::new),
        tested: use_signal(|| None),
        secret: use_signal(|| None),
    };
    let mut asking = use_signal(|| false);
    let (id, name) = (hook.id.clone(), hook.name.clone());
    let changed = *draft.read() != Draft::of(&hook);
    rsx! {
        Breadcrumbs { crumbs: vec![Crumb::to(&t!("automations-routes-webhooks"), Route::Automations(Automations::Webhooks)), Crumb::here(&name)] }
        PageHead { icon: "webhook", title: name, subtitle: hook.url.clone() }
        if !(said.error)().is_empty() { div { style: "margin-bottom:1rem", ErrorAlert { text: (said.error)() } } }
        if let Some(s) = (said.secret)() {
            div { style: "margin-bottom:1rem", Secret { secret: s } }
        }
        if let Some((ok, text)) = (said.tested)() {
            div { class: if ok { "alert success" } else { "alert error" }, role: "status", "data-testid": "webhook-test-result",
                div { class: "alert-title", "{text}" }
            }
        }
        div { class: "card", style: "margin-top:1rem",
            div { style: "display:flex;flex-direction:column;gap:1rem", Fields { draft } }
            div { style: "display:flex;flex-wrap:wrap;gap:0.5rem;margin-top:1rem",
                button { class: "btn btn-filled", r#type: "button", "data-testid": "webhook-save", disabled: !changed,
                    onclick: { let id = id.clone(); move |_| actions::save(st, id.clone(), draft, said) }, {t!("common-save")} }
                button { class: "btn btn-default", r#type: "button", "data-testid": "webhook-test",
                    onclick: { let id = id.clone(); move |_| actions::test(st, id.clone(), said) }, {t!("automations-webhook-send-test")} }
                button { class: "btn btn-default", r#type: "button", "data-testid": "webhook-renew",
                    onclick: { let id = id.clone(); move |_| actions::renew(st, id.clone(), said) }, {t!("automations-webhook-new-key")} }
                button { class: "btn btn-danger", r#type: "button", "data-testid": "webhook-delete", onclick: move |_| asking.set(true), {t!("common-delete")} }
            }
        }
        h2 { class: "section-title", style: "margin:1.5rem 0 0.5rem", {t!("automations-webhook-latest-deliveries")} }
        Deliveries { list }
        if asking() { actions::ConfirmDelete { id: id.clone(), open: asking, said } }
    }
}
