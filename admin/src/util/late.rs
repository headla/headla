//! Writing a signal from a task that outlives its component (`spawn_forever`): the page may be gone when the answer comes, and
//! a plain write to a signal that went with it stops the admin (issue #1234). `crates/arch/tests/late_writes.rs` holds every such
//! task of the features and components to this helper.

use dioxus::prelude::*;

/// Put `value` in `signal` when its component is still there; false, and nothing happens, when it is gone.
pub fn set_if_alive<T: 'static>(mut signal: Signal<T>, value: T) -> bool {
    // Bound first: the write ends before the signal does, and the page is drawn again when it ends.
    let written = signal.try_write().map(|mut held| *held = value);
    written.is_ok()
}

/// No test covers a signal that is gone; the closest, `AppState::in_test_scope`, keeps its one scope, so this draws a component of its own.
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// What the dialog of [`page`] gives a task: whether it is shown, and a signal of its own.
    type Given = (Signal<bool>, Signal<String>);

    thread_local! { static GIVEN: Cell<Option<Given>> = const { Cell::new(None) }; }

    #[component]
    fn Dialog(shown: Signal<bool>) -> Element {
        let error = use_signal(String::new);
        GIVEN.set(Some((shown, error)));
        rsx! { "{error}" }
    }

    fn page() -> Element {
        let shown = use_signal(|| true);
        rsx! { if shown() { Dialog { shown } } }
    }

    #[test]
    fn a_write_reaches_a_signal_that_is_there_and_does_nothing_to_one_that_is_gone() {
        let mut dom = VirtualDom::new(page);
        dom.rebuild_in_place();
        let (shown, error) = GIVEN.get().expect("the dialog is drawn");
        dom.in_runtime(|| {
            assert!(set_if_alive(error, "No".to_string()));
            assert_eq!(*error.peek(), "No");
            assert!(set_if_alive(shown, false));
        });
        dom.render_immediate(&mut dioxus::core::NoOpMutations);
        dom.in_runtime(|| {
            assert!(error.try_peek().is_err(), "the dialog's signal is gone");
            assert!(!set_if_alive(error, "Late".to_string()));
        });
    }
}
