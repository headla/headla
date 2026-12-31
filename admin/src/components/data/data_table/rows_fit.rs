//! A table whose scroll area ends on a whole row (issue #947): the one place that sets it, for every list. The watch runs for the loading list
//! and the empty list too, so their card keeps a floor of its own (issue #1416).

use super::resize::card_id;
use super::table_state::Table;
use crate::platform::row_fit::{keep_page, watch_rows, RowFitWatch};
use dioxus::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Keep the scroll box's height a header plus whole rows (see `platform::row_fit`). It is made again when the rows arrive or go, and the
/// old watch is dropped first: its end takes the card's floor away, which the new one then sets. The scrolled page is put back after that,
/// because it may be clamped while no floor stands (issue #1416).
pub fn use_rows_fit(table: Table, ready: bool) {
    let watch: Rc<RefCell<Option<RowFitWatch>>> = use_hook(Rc::default);
    let kept = watch.clone();
    use_effect(use_reactive!(|(ready,)| {
        let _ = ready;
        let id = card_id(&table.list.peek());
        let restore = keep_page(&id);
        drop(kept.borrow_mut().take());
        *kept.borrow_mut() = watch_rows(&id);
        restore();
    }));
    use_drop(move || drop(watch.borrow_mut().take()));
}
