//! The routes of the `gallery` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::GalleryPage;
use crate::router::{Need, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// Every shared form component in every state (superusers; linked from nowhere): `/admin/components`.
    Page,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Page => [Route::Page],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["components"] => Some(Route::Page),
            _ => None,
        }
    }

    fn path(&self) -> String {
        "/components".into()
    }

    fn title(&self) -> String {
        "Components".into()
    }

    fn panel(&self, _: bool) -> Panel {
        Panel::NOTHING
    }

    fn section(&self) -> String {
        "components".into()
    }

    /// The gallery of components shows samples only: every signed-in person may open it (issue #544).
    fn needs(&self) -> Need {
        Need::Anyone
    }

    fn render(&self) -> Element {
        rsx! { GalleryPage {} }
    }

    /// A list page: it uses the whole width (issue #495).
    fn kind(&self, _: bool) -> crate::components::PageKind {
        crate::components::PageKind::List
    }
}
