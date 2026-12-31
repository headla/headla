//! "Select all N" (issue #257): after the page is selected, one click selects every item that matches the search and the filters, not only the
//! rows of the page, so a bulk action (delete, export of the selection) covers all of them. The ids are fetched in one request, up to
//! [`MOST`]; a list with more matches does not offer it.

use super::filters::filter_json;
use super::View;
use crate::app::state::AppState;
use crate::components::data_table::Table;
use crate::features::items::api as items_api;
use dioxus::prelude::*;

/// The most items "select all" takes (one request for their ids).
pub const MOST: usize = 10_000;

/// Is "select all" offered for a list with `total` matches, of which the page shows `shown`?
pub fn offered(total: usize, shown: usize) -> bool {
    total > shown && total <= MOST
}

/// Select every item that matches the search and the filters of the view.
pub fn select_every(st: AppState, collection: String, view: View, table: Table) {
    let filters = (view.filters)();
    let filter = (!filters.is_empty()).then(|| filter_json(&filters));
    let query = items_api::query(&["id".to_string()], MOST, 1, &(view.search)(), None, filter);
    spawn(async move {
        match items_api::page(st, &collection, &query).await {
            Ok((items, _)) => {
                let ids = items
                    .iter()
                    .filter_map(|i| i.id())
                    .map(|id| id.to_string())
                    .collect();
                let mut selection = table.selection;
                selection.write().set_all(ids);
            }
            Err(e) => st.notify(e, true),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_offered_only_when_more_items_match_than_the_page_shows_and_not_too_many() {
        assert!(offered(82, 25));
        assert!(!offered(25, 25), "the page is everything");
        assert!(!offered(0, 0));
        assert!(offered(MOST, 25));
        assert!(!offered(MOST + 1, 25), "too many for one request");
    }
}
