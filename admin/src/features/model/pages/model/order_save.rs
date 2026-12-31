//! Saving an order dropped by hand (issue #490): one save at a time per list, always the newest order last. A second drop made while
//! the first save is on its way is sent after the answer of the first, so the two requests never reach the server out of order and
//! the list never jumps back to the stored order between them.

use crate::app::state::AppState;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use std::cell::RefCell;
use std::collections::HashSet;
use std::future::Future;

thread_local! {
    /// The lists that have a save on its way (by the key the page gives its list).
    static SAVING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// The right to save one list. Dropping it (the save ended, or the page was left and its task was dropped mid-flight) frees the list.
struct Claim(String);

impl Claim {
    /// The claim on `key`, or `None` when a save of that list is already on its way.
    fn take(key: &str) -> Option<Claim> {
        SAVING
            .with(|s| s.borrow_mut().insert(key.to_string()))
            .then(|| Claim(key.to_string()))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        SAVING.with(|s| s.borrow_mut().remove(&self.0));
    }
}

/// Whether the answer to the save of `mine` ends the waiting: nothing newer was dropped meanwhile.
fn is_last<T: PartialEq>(pending: Option<&T>, mine: &T) -> bool {
    pending == Some(mine)
}

/// Show `order` at once (`pending`) and save it with `send`. When a save of the same list (`key`) is on its way, only the newest order
/// is sent next. A refused save is told to the person; the stored order shows again when no newer order waits.
pub fn save_latest<T, F, Fut>(
    st: AppState,
    key: String,
    mut pending: Signal<Option<T>>,
    order: T,
    send: F,
) where
    T: Clone + PartialEq + 'static,
    F: Fn(T) -> Fut + 'static,
    Fut: Future<Output = Result<(), String>> + 'static,
{
    pending.set(Some(order));
    let Some(claim) = Claim::take(&key) else {
        return;
    };
    spawn(async move {
        let _claim = claim;
        loop {
            let Some(mine) = pending.peek().clone() else {
                break;
            };
            match send(mine.clone()).await {
                Ok(()) => st.reload_schema().await,
                Err(why) => st.notify(t!("model-model-order-refused", why = isolate(&why)), true),
            }
            if is_last(pending.peek().as_ref(), &mine) {
                pending.set(None);
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{is_last, Claim};

    /// Closest test: `the_answer_of_an_older_save_does_not_clear_a_newer_order` (below) covers the order; it has no case for a save
    /// whose task is dropped, which needs the claim itself.
    #[test]
    fn a_save_dropped_mid_flight_frees_its_list() {
        let first = Claim::take("fields:posts").expect("free list");
        assert!(Claim::take("fields:posts").is_none(), "one save at a time");
        assert!(
            Claim::take("fields:pages").is_some(),
            "other lists are free"
        );
        drop(first); // the page was left: the task and its claim are dropped
        assert!(
            Claim::take("fields:posts").is_some(),
            "the next drop is sent"
        );
    }

    /// Closest test: `a_dropped_collection_is_in_the_folder_of_the_row_it_lands_beside_and_on_its_own_at_the_top`
    /// (`collection_order_tests.rs`) is about what a drop makes; this one is about when its answer clears the shown order.
    #[test]
    fn the_answer_of_an_older_save_does_not_clear_a_newer_order() {
        assert!(is_last(Some(&vec![1, 2]), &vec![1, 2]));
        assert!(
            !is_last(Some(&vec![2, 1]), &vec![1, 2]),
            "a newer drop waits"
        );
        assert!(!is_last(None, &vec![1, 2]));
    }
}
