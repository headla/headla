//! The right panel of a data model page (`collection`): the facts of the collection.

use super::PanelView;
use crate::features::model::{self, CollectionAside};
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Entry;

/// The panel of a collection's page in the data model.
pub struct Collection;

/// The view of the collection panel (`collection`).
pub static ENTRY: Collection = Collection;

impl Entry for Collection {
    fn id(&self) -> &'static str {
        "collection"
    }
}

impl PanelView for Collection {
    fn render(&self, route: Route) -> Element {
        match route {
            Route::Model(model::Route::Collection(c)) => {
                rsx! { CollectionAside { key: "{c}", name: c } }
            }
            _ => rsx! {},
        }
    }
}
