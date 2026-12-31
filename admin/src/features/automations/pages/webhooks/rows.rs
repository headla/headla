//! The webhooks table: name, address, events, collections and whether it is on. A row opens the webhook.

use crate::components::data_table::{Column, Row};
use crate::components::lucide::Lucide;
use crate::features::automations::form::events_text;
use crate::features::automations::Route as Automations;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::automations::Webhook;

pub fn columns() -> Vec<Column> {
    vec![
        Column::new("name", &t!("common-name")).min(140).grow(),
        Column::new("url", &t!("automations-form-address"))
            .min(200)
            .grow(),
        Column::new("events", &t!("automations-form-events")).min(160),
        Column::new("collections", &t!("automations-form-collections")).min(160),
        Column::new("enabled", &t!("common-status")).min(96),
    ]
}

/// The collections a webhook listens to as text: all of them, or the keys.
pub fn collections_text(w: &Webhook) -> String {
    if w.collections.is_empty() {
        t!("automations-form-every-collection")
    } else {
        w.collections.join(", ")
    }
}

/// On or off, in words.
pub fn state_text(on: bool) -> String {
    if on {
        t!("automations-webhooks-on")
    } else {
        t!("automations-webhooks-off")
    }
}

fn row(w: &Webhook) -> Row {
    let (name, url) = (w.name.clone(), w.url.clone());
    let (events, collections, state) = (
        events_text(&w.events),
        collections_text(w),
        state_text(w.enabled),
    );
    let badge = if w.enabled { "badge green" } else { "badge" };
    let icon = if w.enabled {
        "circle-check"
    } else {
        "circle-x"
    };
    Row {
        id: w.id.clone(),
        cells: vec![
            rsx! { span { style: "font-weight:500", "{name}" } },
            rsx! { span { class: "mono dimmed", "{url}" } },
            rsx! { "{events}" },
            rsx! { span { class: "dimmed", "{collections}" } },
            rsx! { span { class: "{badge}", Lucide { name: icon.to_string(), size: 12 } "{state}" } },
        ],
        text: vec![
            name.clone(),
            url.clone(),
            events,
            collections,
            state.clone(),
        ],
        title: name,
        details: vec![
            (t!("automations-form-address"), url),
            (t!("common-status"), state),
        ],
        shown: vec![],
        open: Some(Route::Automations(Automations::Webhook(w.id.clone()))),
        changes: vec![],
    }
}

pub fn rows(hooks: &[Webhook]) -> Vec<Row> {
    hooks.iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook(on: bool, collections: &[&str]) -> Webhook {
        Webhook {
            id: "w1".into(),
            name: "Site".into(),
            url: "https://example.com/h".into(),
            collections: collections.iter().map(|c| c.to_string()).collect(),
            events: vec!["created".into(), "updated".into()],
            enabled: on,
            ..Webhook::default()
        }
    }

    #[test]
    fn a_row_says_what_the_webhook_hears_and_whether_it_is_on() {
        let r = &rows(&[hook(true, &[])])[0];
        assert_eq!(
            r.text,
            [
                "Site",
                "https://example.com/h",
                "Created, Updated",
                "Every collection",
                "On"
            ]
        );
        let off = &rows(&[hook(false, &["articles", "pages"])])[0];
        assert_eq!(
            (off.text[3].as_str(), off.text[4].as_str()),
            ("articles, pages", "Off")
        );
    }

    #[test]
    fn a_row_opens_its_webhook() {
        let r = &rows(&[hook(true, &[])])[0];
        assert_eq!(
            r.open,
            Some(Route::Automations(Automations::Webhook("w1".into())))
        );
    }
}
