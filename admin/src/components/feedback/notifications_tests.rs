//! The toasts are the app's to keep: the component draws what it is given and reports a close button through `on_dismiss` with the
//! toast's id (issue #182).

use super::*;
use crate::components::press;
use std::cell::RefCell;

thread_local! { static DISMISSED: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) }; }

fn toast(id: u64, shown: bool) -> Toast {
    Toast {
        id,
        text: format!("Message {id}"),
        error: false,
        shown,
        once: false,
    }
}

fn app() -> Element {
    // Toast 7 is only announced (no card); 8 and 9 are cards.
    let toasts = vec![toast(7, false), toast(8, true), toast(9, true)];
    rsx! { Notifications { toasts, on_dismiss: |id| DISMISSED.with(|d| d.borrow_mut().push(id)) } }
}

// The closest test is `a_badge_column_fits_the_longest_action_label` (`app/labels_tests.rs`); it cannot be extended, because it reads
// a label table and this reads the toasts a parent hands over.
#[test]
fn the_close_button_of_a_toast_reports_its_id() {
    DISMISSED.with(|d| d.borrow_mut().clear());
    assert!(press(app, 1), "two cards, so two close buttons");
    assert_eq!(DISMISSED.with(|d| d.borrow().clone()), [9]);
    assert!(
        !press(app, 2),
        "an announced-only toast has no card to close"
    );
}
