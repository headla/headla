//! The right panel of a list page: the selected row, or what the page is about (`view.rs`).

mod view;

use super::PanelView;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Entry;
use view::ListAside;
pub(crate) use view::SelectedRow;

/// The panel of a list: the row that is selected.
pub struct List;

/// The view of the list panel (`list`).
pub static ENTRY: List = List;

impl Entry for List {
    fn id(&self) -> &'static str {
        "list"
    }
}

impl PanelView for List {
    fn render(&self, route: Route) -> Element {
        rsx! { ListAside { route } }
    }
}
