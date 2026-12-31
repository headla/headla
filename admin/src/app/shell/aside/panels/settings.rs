//! The right panel of the project settings (`settings`): the saved settings at a glance, when they last changed and the server version.

use super::PanelView;
use crate::features::settings::{self, SettingsPanel};
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Entry;

/// The panel of the project settings.
pub struct Settings;

/// The view of the settings panel (`settings`).
pub static ENTRY: Settings = Settings;

impl Entry for Settings {
    fn id(&self) -> &'static str {
        "settings"
    }
}

impl PanelView for Settings {
    fn render(&self, route: Route) -> Element {
        match route {
            Route::Settings(settings::Route::Page) => rsx! { SettingsPanel {} },
            _ => rsx! {},
        }
    }
}
