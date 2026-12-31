//! The menu of the header of one collection's model (issue #546): Open items for a person who may read its items, Delete collection for
//! one who may delete from the data model, unless Headla made it (issue #1447). A person who may only read the data model and not the items gets no menu at all.

use crate::app::state::{AppState, Rights};
use crate::components::MenuItem;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::model::system::collection_stays;

/// The test ids of the entries of the menu of the collection `name`, in order; `items` is whether the person may read the items of the collection.
pub fn menu_entries(name: &str, r: Rights, items: bool) -> Vec<&'static str> {
    let delete = r.delete && !collection_stays(name);
    [("open-items", items), ("delete-collection", delete)]
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(id, _)| id)
        .collect()
}

/// The menu of the collection `name`: the delete asks first (`confirm`) and is red.
pub fn menu(st: AppState, r: Rights, name: &str, confirm: Signal<bool>) -> Vec<MenuItem> {
    let open = name.to_string();
    menu_entries(name, r, Rights::reads(&st, name))
        .into_iter()
        .map(|entry| match entry {
            "open-items" => {
                let open = open.clone();
                MenuItem::new(
                    &t!("model-model-open-items"),
                    entry,
                    EventHandler::new(move |_| st.navigate(Route::list_of(&open))),
                )
            }
            _ => MenuItem::asks_to_delete(&t!("model-model-delete-collection-2"), entry, confirm),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest tests are in `actions_tests.rs`; they cannot be extended, because they are about what a field dialog sends, not the
    // header of the page.
    #[test]
    fn the_menu_of_a_collection_offers_only_what_the_person_may_do() {
        let all = Rights::from(|_| true);
        assert_eq!(
            menu_entries("articles", all, true),
            ["open-items", "delete-collection"]
        );
        assert_eq!(menu_entries("files", all, true), ["open-items"]);
        assert_eq!(menu_entries("articles", all, false), ["delete-collection"]);
        let reader = Rights::default();
        assert!(
            menu_entries("articles", reader, false).is_empty(),
            "a reader of the model alone gets no menu"
        );
        assert_eq!(menu_entries("articles", reader, true), ["open-items"]);
        assert_eq!(
            menu_entries(
                "articles",
                Rights {
                    create: true,
                    change: true,
                    delete: false
                },
                true
            ),
            ["open-items"]
        );
    }
}
