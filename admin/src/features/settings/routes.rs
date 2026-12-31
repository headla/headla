//! The routes of the `settings` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::server::ServerPage;
use super::pages::settings::SettingsPage;
use crate::i18n::t;
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The project settings: `/admin/settings`.
    Page,
    /// The state of the server: `/admin/server` (issue #341).
    Server,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Page => [Route::Page],
            Route::Server => [Route::Server],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["settings"] => Some(Route::Page),
            ["server"] => Some(Route::Server),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::Page => "/settings".into(),
            Route::Server => "/server".into(),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::Page => t!("settings-hub-project-settings"),
            Route::Server => t!("settings-server-title"),
        }
    }

    /// Settings shows the saved settings and when they changed (issue #351: the settings view); Server status has nothing beside it.
    fn panel(&self, _: bool) -> Panel {
        match self {
            Route::Page => Panel::of("settings"),
            Route::Server => Panel::NOTHING,
        }
    }

    /// The settings are a form; the state of the server is one card, in the same column.
    fn kind(&self, _: bool) -> PageKind {
        match self {
            Route::Page => PageKind::Form,
            Route::Server => PageKind::Form,
        }
    }

    /// Each page is its own section: Server status has its own entry in the System group of the hub, marked while it is open (issue #342).
    fn section(&self) -> String {
        match self {
            Route::Page => "settings".into(),
            Route::Server => "server".into(),
        }
    }

    /// The project settings need the right to read them (a person who may not change them sees them without the buttons); the state
    /// of the server, as before, the right to change them (issue #544).
    fn needs(&self) -> Need {
        match self {
            Route::Page => Need::on("headla:settings", "select"),
            Route::Server => Need::on("headla:settings", "update"),
        }
    }

    fn render(&self) -> Element {
        match self {
            Route::Page => rsx! { SettingsPage {} },
            Route::Server => rsx! { ServerPage {} },
        }
    }
}
