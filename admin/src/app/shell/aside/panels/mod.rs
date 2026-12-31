//! The views of the right panel: a registry with one module per view. A view is a file, or a folder with a `mod.rs`, that has
//! `pub static ENTRY` of a type implementing [`PanelView`] (its id is the name the page gives in `Screen::panel`). The list is
//! generated from the folder (`build.rs`), so a new view is a new module here and no edit to the shell or to another page. A
//! page asks for a view by its id; a view the registry does not know draws nothing.

use crate::router::{Panel, Route};
use dioxus::prelude::*;
use headla_core::{Entry, Registry};
use std::sync::OnceLock;

/// One view of the right panel: what it draws for the page it is shown on.
pub trait PanelView: Entry {
    /// The contents of the panel for `route` (the page the panel is beside).
    fn render(&self, route: Route) -> Element;
}

include!(concat!(env!("OUT_DIR"), "/panels.rs"));

/// The selected row of a list, shown by every page that has an activity list (issue #512).
pub(crate) use list::SelectedRow;

/// The views of the panel, as a registry of their own.
pub fn builtin() -> Registry<dyn PanelView> {
    Registry::new(entries())
}

/// The views of the panel as one shared value.
pub fn shared() -> &'static Registry<dyn PanelView> {
    static SHARED: OnceLock<Registry<dyn PanelView>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The view with this id; None for an id the registry does not know.
pub fn view(id: &str) -> Option<&'static dyn PanelView> {
    shared().get(id)
}

/// The panel the page asked for, drawn beside `route`; nothing for a page without a panel.
pub fn render(panel: Panel, route: Route) -> Element {
    match view(panel.id()) {
        Some(v) => v.render(route),
        None => rsx! {},
    }
}

#[cfg(test)]
#[path = "panels_tests.rs"]
mod tests;
