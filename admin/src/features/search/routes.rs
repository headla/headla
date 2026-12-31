//! The routes of the `search` feature: the page of all results of the global search at `/admin/search`.

use super::pages::results::ResultsPage;
use crate::i18n::t;
use crate::router::{Need, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// Every hit of a search, up to 20 of each collection: `/admin/search?q=…`.
    Results,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Results => [Route::Results],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["search"] => Some(Route::Results),
            _ => None,
        }
    }

    fn path(&self) -> String {
        "/search".into()
    }

    fn title(&self) -> String {
        t!("search-results-title")
    }

    fn panel(&self, _: bool) -> Panel {
        Panel::NOTHING
    }

    fn section(&self) -> String {
        "search".into()
    }

    /// A list page: the results take the whole width, as their head does (issue #495).
    fn kind(&self, _: bool) -> crate::components::PageKind {
        crate::components::PageKind::List
    }

    /// Anyone signed in may search: what they find is what they may read, decided by the server for each collection.
    fn needs(&self) -> Need {
        Need::Anyone
    }

    fn render(&self) -> Element {
        rsx! { ResultsPage {} }
    }
}
