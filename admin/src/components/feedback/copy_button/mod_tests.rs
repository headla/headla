//! The copy button says its result through the [`Announcer`] the app provides, and stays silent without one (issue #182).

use super::*;
use std::cell::RefCell;

thread_local! { static SAID: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) }; }

/// Report a good and a failed copy, with a stub announcer that writes down what it is told, or with none.
fn report_in_scope(with_announcer: bool) {
    fn app_with() -> Element {
        run(true)
    }
    fn app_without() -> Element {
        run(false)
    }
    fn run(with_announcer: bool) -> Element {
        let a = with_announcer.then(|| {
            Announcer::new(Callback::new(|said: (String, bool)| {
                SAID.with(|s| s.borrow_mut().push(said))
            }))
        });
        report(a, true);
        report(a, false);
        rsx! {}
    }
    let mut dom = VirtualDom::new(if with_announcer {
        app_with
    } else {
        app_without
    });
    dom.rebuild(&mut dioxus::core::NoOpMutations);
}

// Closest: `an_activated_row_fills_the_panel_of_the_host_and_is_the_keyboard_row` (grid_tests.rs) stubs a context the same way. The
// clipboard itself only exists in the browser, so the test goes through `report`, the step after the copy.
#[test]
fn a_copy_reaches_the_announcer_and_is_silent_without_one() {
    SAID.with(|s| s.borrow_mut().clear());
    report_in_scope(false);
    assert!(SAID.with(|s| s.borrow().is_empty()));
    report_in_scope(true);
    assert_eq!(
        SAID.with(|s| s.borrow().clone()),
        [
            ("Copied".to_string(), false),
            ("Could not copy".to_string(), true)
        ]
    );
}
