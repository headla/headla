//! A table that folds into two lines when its card is narrower than its columns need (issue #465).

use super::resize::header_id;
use super::table_state::Table;
use crate::platform::narrow::{watch_narrow, NarrowWatch};
use dioxus::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// While `on` and the rows show, keep the card's `data-narrow` right: it is set when the card is narrower than the grid's `--dt-min`.
pub fn use_narrow(table: Table, first: Option<String>, on: bool, ready: bool) {
    let watch: Rc<RefCell<Option<NarrowWatch>>> = use_hook(Rc::default);
    let kept = watch.clone();
    use_effect(use_reactive!(|(first, on, ready)| {
        let head = first
            .filter(|_| on && ready)
            .map(|k| header_id(&table.list.peek(), &k));
        // A new watch replaces the old one, which stops when dropped.
        *kept.borrow_mut() = head.and_then(|id| watch_narrow(&id));
    }));
    use_drop(move || drop(watch.borrow_mut().take()));
}
