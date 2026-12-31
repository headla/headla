//! The page of an address that no page of the admin answers (issue #262): it says so in plain words and links back to the start. It is
//! the last feature the router asks, so it answers every address that no other feature has (`routes.rs`).

pub mod routes;

use crate::components::NotFound;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// The page itself: what is missing and the link back.
#[component]
pub fn MissingPage() -> Element {
    rsx! { NotFound { title: t!("not-found-page-title"), text: t!("not-found-page-text") } }
}

/// In place of a page the person may not use (issue #544): what is wrong, which page it is (`page`, its name) and the link back, never the
/// page with actions that fail.
#[component]
pub fn NoAccessPage(page: String) -> Element {
    rsx! { NotFound { title: t!("not-found-no-access-title"), text: t!("not-found-no-access-text", page = isolate(&page)), testid: "no-access", icon: "shield" } }
}

/// In place of a page when what the person may do could not be read (review of #544): it says so and offers to read again, and it
/// never claims the page is closed to them.
#[component]
pub fn AbilitiesFailedPage(retry: EventHandler<()>) -> Element {
    rsx! { NotFound { title: t!("not-found-abilities-failed-title"), text: t!("not-found-abilities-failed-text"), testid: "abilities-failed", icon: "triangle-exclamation-point", retry } }
}
