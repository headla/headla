//! The routes of the `automations` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::webhook::WebhookPage;
use super::pages::webhooks::WebhooksPage;
use crate::i18n::t;
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The webhooks: `/admin/webhooks`.
    Webhooks,
    /// One webhook, with its deliveries: `/admin/webhooks/{id}`.
    Webhook(String),
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Webhooks => [Route::Webhooks],
            Route::Webhook(_) => [Route::Webhook("1".into())],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["webhooks"] => Some(Route::Webhooks),
            ["webhooks", id] => Some(Route::Webhook(id.to_string())),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::Webhooks => "/webhooks".into(),
            Route::Webhook(id) => format!("/webhooks/{id}"),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::Webhooks => t!("automations-routes-webhooks"),
            Route::Webhook(_) => t!("automations-routes-webhook"),
        }
    }

    /// The list has the panel of the selected row (with the button that opens it); one webhook has none.
    fn panel(&self, _: bool) -> Panel {
        match self {
            Route::Webhooks => Panel::of("list"),
            Route::Webhook(_) => Panel::NOTHING,
        }
    }

    /// One webhook is a form; the webhooks are a list.
    fn kind(&self, _: bool) -> PageKind {
        match self {
            Route::Webhook(_) => PageKind::Form,
            Route::Webhooks => PageKind::List,
        }
    }

    fn section(&self) -> String {
        "webhooks".into()
    }

    /// The webhooks and their deliveries need the right to read them (issue #544).
    fn needs(&self) -> Need {
        Need::on("headla:webhooks", "select")
    }

    fn render(&self) -> Element {
        match self {
            Route::Webhooks => rsx! { WebhooksPage {} },
            Route::Webhook(id) => rsx! { WebhookPage { id: id.clone() } },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_pages_have_their_addresses_and_read_them_back() {
        assert_eq!(Route::Webhooks.path(), "/webhooks");
        assert_eq!(Route::Webhook("w1".into()).path(), "/webhooks/w1");
        assert_eq!(Route::parse(&["webhooks"]), Some(Route::Webhooks));
        assert_eq!(
            Route::parse(&["webhooks", "w1"]),
            Some(Route::Webhook("w1".into()))
        );
        assert_eq!(Route::parse(&["webhooks", "w1", "x"]), None);
        assert_eq!(Route::parse(&["jobs"]), None);
    }

    #[test]
    fn the_list_has_a_panel_and_one_webhook_has_none() {
        assert_eq!(Route::Webhooks.panel(false), Panel::of("list"));
        assert_eq!(Route::Webhook("w1".into()).panel(false), Panel::NOTHING);
    }

    #[test]
    fn both_pages_belong_to_the_webhooks_entry_of_the_sidebar() {
        assert_eq!(Route::Webhooks.section(), "webhooks");
        assert_eq!(Route::Webhook("w1".into()).section(), "webhooks");
    }
}
