//! The right panel of an item page (`item`): the item's details, history and translations; a single-item collection's page too.

use super::PanelView;
use crate::features::items::{self, ItemAside};
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Entry;

/// The panel of an item page.
pub struct Item;

/// The view of the item panel (`item`).
pub static ENTRY: Item = Item;

impl Entry for Item {
    fn id(&self) -> &'static str {
        "item"
    }
}

impl PanelView for Item {
    fn render(&self, route: Route) -> Element {
        match route {
            Route::Items(items::Route::Edit(c, id)) => {
                rsx! { ItemAside { key: "{c}-{id}", collection: c, id: Some(id) } }
            }
            Route::Items(items::Route::New(c)) => {
                rsx! { ItemAside { key: "{c}-new", collection: c, id: None } }
            }
            Route::Items(items::Route::List(c)) => {
                rsx! { ItemAside { key: "{c}-single", collection: c, id: None, single: true } }
            }
            _ => rsx! {},
        }
    }
}
