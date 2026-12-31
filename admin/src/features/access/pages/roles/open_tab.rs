//! Opening a role's page on a given tab (issue #1369): a cell that comes from an access policy leads to the Policies block in the Details
//! tab of the role that has the policy attached. This role's page switches its tab through `TabHandle`; another role's page is
//! made new by the router, so the tab it should start on is left in `ask` and taken by `take` when that page is built.

use dioxus::prelude::*;
use std::cell::RefCell;

/// The tab key of the Details tab.
pub const DETAILS: &str = "details";

thread_local! {
    static WANTED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The tab the next role page starts on, once.
pub fn ask(tab: &str) {
    WANTED.with(|w| *w.borrow_mut() = Some(tab.to_string()));
}

/// The tab that was asked for, or the default; it is asked for once, so the next page starts on the default again.
pub fn take(default: &str) -> String {
    WANTED
        .with(|w| w.borrow_mut().take())
        .unwrap_or_else(|| default.to_string())
}

/// The tab of the role page that is open, for a cell on it that leads to another tab.
#[derive(Clone, Copy)]
pub struct TabHandle(pub Signal<String>);

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `a_policy_of_a_base_reaches_the_role_and_names_the_policy` (base_policy_tests.rs), which is about the logic;
    // the hand-over of the tab is a different piece.
    #[test]
    fn a_tab_asked_for_is_taken_once() {
        assert_eq!(take("permissions"), "permissions");
        ask(DETAILS);
        assert_eq!(take("permissions"), "details");
        assert_eq!(take("permissions"), "permissions");
    }
}
