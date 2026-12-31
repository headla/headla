//! The place in the list and the address bar (issue #257): when the list opens, the page, size, search, sort and filters the address asks for are put
//! in the table; when any of them changes, the address is rewritten (the same history entry, so that Back leaves the list and does not step through
//! its pages). Back from an item page then lands on the list as the person left it, and so does a reload.

use super::place::{self, Place};
use super::View;
use crate::components::data_table::{Table, PAGE_SIZES};
use crate::platform::{history, location};
use dioxus::prelude::*;

/// The rows per page a list opens with when the person has not chosen another.
pub const DEFAULT_SIZE: usize = 25;

/// The place the address bar asks for.
pub fn from_address() -> Place {
    place::read(&location::search())
}

/// Put the place into the table: the page, the page size (one the footer offers), the sort.
pub fn restore(table: Table, place: &Place) {
    let (mut page, mut size, mut sort) = (table.page, table.size, table.sort);
    page.set(place.page);
    if let Some(n) = place.size.filter(|n| PAGE_SIZES.contains(n)) {
        size.set(n);
    }
    sort.set(place.sort.clone());
}

/// The place as the table and the view hold it now.
fn current(table: Table, view: View) -> Place {
    Place {
        page: (table.page)(),
        size: Some((table.size)()).filter(|n| *n != DEFAULT_SIZE),
        search: (view.search)(),
        sort: (table.sort)(),
        filters: (view.filters)(),
    }
}

/// Keep the address in step with the place: written whenever it changes.
pub fn use_place_in_address(table: Table, view: View) {
    use_effect(move || {
        let query = place::write(&current(table, view));
        if location::search() != query {
            history::replace(&format!("{}{query}", location::path()));
        }
    });
}
