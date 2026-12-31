//! The routes of the `jobs` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::jobs::JobsPage;
use crate::i18n::t;
use crate::router::{Need, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The background job queue: `/admin/jobs`.
    Queue,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Queue => [Route::Queue],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["jobs"] => Some(Route::Queue),
            _ => None,
        }
    }

    fn path(&self) -> String {
        "/jobs".into()
    }

    fn title(&self) -> String {
        t!("common-jobs")
    }

    fn panel(&self, _: bool) -> Panel {
        Panel::of("list")
    }

    fn section(&self) -> String {
        "jobs".into()
    }

    /// The queue needs the right to read the jobs (issue #544).
    fn needs(&self) -> Need {
        Need::on("headla:jobs", "select")
    }

    fn render(&self) -> Element {
        rsx! { JobsPage {} }
    }

    /// A list page: it uses the whole width (issue #495).
    fn kind(&self, _: bool) -> crate::components::PageKind {
        crate::components::PageKind::List
    }
}
