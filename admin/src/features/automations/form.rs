//! The form of a webhook, shared by the dialog that makes one and the page that changes one: what the person typed (`Draft`), the body
//! it becomes, and the fields (name, address, events, collections, on/off).

use crate::app::state::AppState;
use crate::components::{CheckboxGroup, MultiSelect, Opt, Switch, TextField};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::automations::{Webhook, WebhookBody};

/// The events a webhook can listen to, as the API names them.
pub const EVENTS: [&str; 3] = ["created", "updated", "deleted"];

/// What the form holds.
#[derive(Clone, PartialEq, Debug)]
pub struct Draft {
    pub name: String,
    pub url: String,
    pub collections: Vec<String>,
    pub events: Vec<String>,
    pub enabled: bool,
}

impl Default for Draft {
    /// A new webhook listens to every change of every collection and is switched on.
    fn default() -> Draft {
        Draft {
            name: String::new(),
            url: String::new(),
            collections: vec![],
            events: EVENTS.iter().map(|e| e.to_string()).collect(),
            enabled: true,
        }
    }
}

impl Draft {
    /// The form of a webhook that exists.
    pub fn of(w: &Webhook) -> Draft {
        Draft {
            name: w.name.clone(),
            url: w.url.clone(),
            collections: w.collections.clone(),
            events: w.events.clone(),
            enabled: w.enabled,
        }
    }

    /// The body to send: every field, so a save says the whole of what the form shows.
    pub fn body(&self) -> WebhookBody {
        WebhookBody {
            name: Some(self.name.trim().to_string()),
            url: Some(self.url.trim().to_string()),
            collections: Some(self.collections.clone()),
            events: Some(self.events.clone()),
            enabled: Some(self.enabled),
        }
    }
}

/// The words of an event: created, updated, removed.
fn event_label(event: &str) -> String {
    match event {
        "created" => t!("common-created"),
        "updated" => t!("automations-form-event-updated"),
        _ => t!("common-deleted"),
    }
}

/// The events as a person reads them, for a list or a table cell.
pub fn events_text(events: &[String]) -> String {
    events
        .iter()
        .map(|e| event_label(e))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The fields of the form.
#[component]
pub fn Fields(draft: Signal<Draft>) -> Element {
    let st = use_context::<AppState>();
    let mut draft = draft;
    let schema = st.schema.read().clone().unwrap_or_default();
    let collections: Vec<Opt> = schema
        .collections
        .iter()
        .map(|c| Opt::new(c.name.clone(), c.title()))
        .collect();
    let events: Vec<Opt> = EVENTS
        .iter()
        .map(|e| Opt::new(e.to_string(), event_label(e)))
        .collect();
    let now = draft.read().clone();
    rsx! {
        TextField { label: t!("common-name"), value: now.name, required: true, testid: "webhook-name",
            placeholder: t!("automations-form-rebuild-the-site"), description: t!("automations-form-what-this-webhook-is-for"),
            oninput: move |v| draft.write().name = v }
        TextField { label: t!("automations-form-address"), value: now.url, required: true, kind: "url", testid: "webhook-url",
            placeholder: t!("automations-form-address-example"), description: t!("automations-form-where-the-deliveries-go-https"),
            oninput: move |v| draft.write().url = v }
        div { class: "field",
            div { class: "label", id: "webhook-events-label", {t!("automations-form-events")} }
            CheckboxGroup { label: t!("automations-form-events"), options: events, value: now.events, testid: "webhook-events",
                onchange: move |v| draft.write().events = v }
            div { class: "description", {t!("automations-form-which-changes-send-a-delivery")} }
        }
        div { class: "field",
            div { class: "label", {t!("automations-form-collections")} }
            MultiSelect { value: now.collections, options: collections, testid: "webhook-collections",
                aria_label: t!("automations-form-collections"), placeholder: t!("automations-form-every-collection"),
                onchange: move |v| draft.write().collections = v }
            div { class: "description", {t!("automations-form-none-chosen-means-every-collection")} }
        }
        div { class: "field",
            Switch { label: t!("automations-form-send-deliveries"), checked: now.enabled, testid: "webhook-enabled",
                onchange: move |v| draft.write().enabled = v }
        }
    }
}

/// The key, with how a receiver uses it.
#[component]
pub fn Secret(secret: String) -> Element {
    rsx! {
        div { class: "alert accent",
            div {
                div { class: "alert-title", {t!("automations-webhooks-copy-this-key-now-it")} }
                div { class: "mono", style: "user-select:all;word-break:break-all", "data-testid": "webhook-secret", "{secret}" }
            }
        }
        p { class: "dimmed", style: "margin:0.75rem 0 0", {t!("automations-webhooks-the-receiver-checks-the-signature")} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_form_listens_to_everything_and_is_on() {
        let d = Draft::default();
        assert_eq!(d.events, ["created", "updated", "deleted"]);
        assert_eq!((d.collections.len(), d.enabled), (0, true));
    }

    #[test]
    fn the_body_has_every_field_and_trims_the_text() {
        let d = Draft {
            name: " Site ".into(),
            url: " https://e.com/h ".into(),
            collections: vec!["articles".into()],
            events: vec!["created".into()],
            enabled: false,
        };
        let b = d.body();
        assert_eq!(b.name.as_deref(), Some("Site"));
        assert_eq!(b.url.as_deref(), Some("https://e.com/h"));
        assert_eq!(
            (b.collections, b.events, b.enabled),
            (
                Some(vec!["articles".to_string()]),
                Some(vec!["created".to_string()]),
                Some(false)
            )
        );
    }

    #[test]
    fn a_form_of_a_webhook_that_exists_holds_what_it_has() {
        let w = Webhook {
            id: "w".into(),
            name: "Site".into(),
            url: "https://e.com/h".into(),
            events: vec!["updated".into()],
            ..Webhook::default()
        };
        let d = Draft::of(&w);
        assert_eq!(
            (d.name.as_str(), d.events, d.enabled),
            ("Site", vec!["updated".to_string()], false)
        );
    }

    #[test]
    fn events_read_as_words_in_order() {
        assert_eq!(
            events_text(&["created".into(), "deleted".into()]),
            "Created, Deleted"
        );
    }
}
