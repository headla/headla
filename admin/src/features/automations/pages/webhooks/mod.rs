//! Webhooks: the table of the webhooks of the project, with a dialog to make one (its key is shown once). A row opens the webhook, with
//! its deliveries. Administrators only by default.

mod create;
mod rows;

use crate::app::state::AppState;
use crate::components::data_table::{use_table, DataTable};
use crate::components::{Action, ErrorAlert, PageHead};
use crate::features::automations::api as automations_api;
use crate::i18n::t;
use create::NewWebhookModal;
use dioxus::prelude::*;

#[component]
pub fn WebhooksPage() -> Element {
    let st = use_context::<AppState>();
    let columns = rows::columns();
    let table = use_table("webhooks", &columns, 25);
    let mut creating = use_signal(|| false);
    let data = use_resource(move || async move {
        let _ = (st.version)();
        automations_api::all(st).await
    });
    let (hooks, loading) = match &*data.read() {
        None => (vec![], true),
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok(list)) => (list.clone(), false),
    };
    rsx! {
        PageHead { icon: "webhook",
            title: t!("automations-routes-webhooks"),
            subtitle: t!("automations-webhooks-tell-another-service-when-content"),
            action: Action::new(&t!("automations-webhooks-new-webhook"), "new-webhook", EventHandler::new(move |_| creating.set(true))).labelled(),
        }
        DataTable {
            table,
            columns,
            rows: rows::rows(&hooks),
            loading,
            noun: t!("automations-webhooks-noun-webhook"),
            nouns: t!("automations-webhooks-nouns-webhooks"),
            empty: t!("automations-webhooks-no-webhooks-yet-make-one"),
            testid: "webhooks-table",
            row_testid: "webhook-row",
        }
        if creating() { NewWebhookModal { open: creating } }
    }
}
