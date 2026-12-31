//! The components that move the person ask the [`Shell`] the app provides (issue #182): a link click navigates through it, the panel
//! button toggles through it, and without one they do nothing.

use super::super::link::Link;
use super::super::page_head::AsideToggle;
use super::*;
use crate::components::press;
use std::cell::RefCell;

thread_local! {
    /// What the stub shell was asked, in order ("go /x", "toggle").
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// What the stub shell answers to "does this page have a panel?".
    static PANEL: RefCell<bool> = const { RefCell::new(true) };
}

fn asked() -> Vec<String> {
    ASKED.with(|a| a.borrow().clone())
}

fn reset(panel: bool) {
    ASKED.with(|a| a.borrow_mut().clear());
    PANEL.with(|p| *p.borrow_mut() = panel);
}

fn note(what: String) {
    ASKED.with(|a| a.borrow_mut().push(what));
}

/// A shell that writes down every move it is asked for.
fn stub() -> Shell {
    Shell {
        navigate: Callback::new(|to: Route| note(format!("go {}", to.path()))),
        aside_available: Callback::new(|()| PANEL.with(|p| *p.borrow())),
        aside_open: Callback::new(|()| false),
        toggle_aside: Callback::new(|()| note("toggle".into())),
        open_aside: Callback::new(|()| note("open".into())),
        close_aside: Callback::new(|()| note("close".into())),
    }
}

fn link_with_shell() -> Element {
    use_context_provider(stub);
    rsx! { Link { to: Route::parse("/settings"), "Settings" } }
}

fn link_alone() -> Element {
    rsx! { Link { to: Route::parse("/settings"), "Settings" } }
}

fn toggle_with_shell() -> Element {
    use_context_provider(stub);
    rsx! { AsideToggle {} }
}

fn toggle_alone() -> Element {
    rsx! { AsideToggle {} }
}

// The closest test is `a_badge_column_fits_the_longest_action_label` (`app/labels_tests.rs`); it cannot be extended, because it
// reads a label table and these components read the shell.
#[test]
fn a_link_click_asks_the_shell_to_navigate() {
    reset(true);
    assert!(press(link_with_shell, 0));
    assert_eq!(
        asked(),
        [format!("go {}", Route::parse("/settings").path())]
    );
}

#[test]
fn a_link_without_a_shell_does_nothing_and_does_not_fail() {
    reset(true);
    assert!(press(link_alone, 0));
    assert!(asked().is_empty());
}

#[test]
fn the_panel_button_toggles_through_the_shell() {
    reset(true);
    assert!(press(toggle_with_shell, 0));
    assert_eq!(asked(), ["toggle"]);
}

#[test]
fn a_page_without_a_panel_has_no_panel_button() {
    reset(false);
    assert!(!press(toggle_with_shell, 0), "the shell says: no panel");
    assert!(!press(toggle_alone, 0), "no shell: no button either");
    assert!(asked().is_empty());
}
