//! The routes of the `not_found` feature: any address below `/admin` that no other feature answers, and the page it draws (`Screen`).

use super::MissingPage;
use crate::i18n::t;
use crate::router::{Need, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// An address that is no page, below `/admin` (`nowhere`, `content/a/b/c`).
    Address(String),
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Address(_) => [Route::Address("nowhere".into())],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        (!parts.is_empty()).then(|| Route::Address(parts.join("/")))
    }

    fn path(&self) -> String {
        match self {
            Route::Address(rest) => format!("/{rest}"),
        }
    }

    fn title(&self) -> String {
        t!("not-found-page-title").to_string()
    }

    fn panel(&self, _: bool) -> Panel {
        Panel::NOTHING
    }

    fn section(&self) -> String {
        "home".into()
    }

    /// An address that is no page says so to everyone (issue #544).
    fn needs(&self) -> Need {
        Need::Anyone
    }

    fn render(&self) -> Element {
        rsx! { MissingPage {} }
    }

    /// A list page: it uses the whole width (issue #495).
    fn kind(&self, _: bool) -> crate::components::PageKind {
        crate::components::PageKind::List
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_address_with_words_is_missing_and_it_prints_back_as_typed() {
        // The start address is not missing: the home page answers it (issue #262).
        assert_eq!(Route::parse(&[]), None);
        assert_eq!(
            Route::parse(&["content", "a", "b"]),
            Some(Route::Address("content/a/b".into()))
        );
        let missing = Route::Address("content/a/b".into());
        assert_eq!(missing.path(), "/content/a/b");
        assert_eq!(missing.section(), "home");
    }
}
