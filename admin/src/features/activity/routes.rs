//! The routes of the `activity` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::activity::ActivityPage;
use crate::i18n::t;
use crate::router::{Need, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The activity list: `/admin/activity`.
    Log,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Log => [Route::Log],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["activity"] => Some(Route::Log),
            _ => None,
        }
    }

    fn path(&self) -> String {
        "/activity".into()
    }

    fn title(&self) -> String {
        t!("common-activity")
    }

    fn panel(&self, _: bool) -> Panel {
        Panel::of("list")
    }

    fn section(&self) -> String {
        "activity".into()
    }

    /// The activity needs the right to read it (issue #544).
    fn needs(&self) -> Need {
        Need::on("headla:activity", "select")
    }

    fn render(&self) -> Element {
        rsx! { ActivityPage {} }
    }

    /// A list page: it uses the whole width (issue #495).
    fn kind(&self, _: bool) -> crate::components::PageKind {
        crate::components::PageKind::List
    }
}
