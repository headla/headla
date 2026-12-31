//! Leaving a page that holds changes that are not saved (issue #255). A page with such changes says so (`unsaved`); going anywhere
//! else in the admin (a sidebar link, Cancel, a breadcrumb, back) then does not go at once: it makes the destination wait in
//! `leaving` while the shell asks "Discard your changes?". Discarding goes on to the destination, keeping the edit stays.

use super::AppState;
use crate::router::Route;
use dioxus::prelude::*;

/// Does going from `current` to `to` need the question? Only when there are unsaved changes and the page really changes.
pub fn must_ask(unsaved: bool, current: &Route, to: &Route) -> bool {
    unsaved && current != to
}

impl AppState {
    /// Go to a page: a new browser history entry, so back and forward work. With unsaved changes the page first asks.
    pub fn navigate(self, r: Route) {
        if must_ask(*self.unsaved.peek(), &self.route.peek(), &r) {
            let mut leaving = self.leaving;
            leaving.set(Some(r));
        } else {
            self.go(r);
        }
    }

    /// Go to a page without asking: the changes (if any) are dropped.
    pub fn go(self, r: Route) {
        // The page scrolls inside the shell's main area.
        crate::platform::dom::scroll_main_to_top();
        self.go_in_place(r);
    }

    /// The same for an address that shows more or less of the page the person is on (a file of the library, issue #1470): the page stays where
    /// it is scrolled to.
    pub fn go_in_place(mut self, r: Route) {
        self.unsaved.set(false);
        crate::platform::history::push(&r.path());
        self.route.set(r);
    }

    /// Show a page without adding a history entry (redirects, old links).
    pub fn replace(mut self, r: Route) {
        crate::platform::history::replace(&r.path());
        self.route.set(r);
    }

    /// The person went back or forward to `next` (the address bar already shows it): with unsaved changes the address goes back to this page
    /// and the question is asked; else the page follows the address.
    pub fn follow(mut self, next: Route) {
        let current = self.route.peek().clone();
        if current == next {
            return;
        }
        if must_ask(*self.unsaved.peek(), &current, &next) {
            crate::platform::history::push(&current.path());
            self.leaving.set(Some(next));
        } else {
            self.route.set(next);
        }
    }

    /// "Discard": go where the person was going.
    pub fn discard(mut self) {
        let wanted = self.leaving.peek().clone();
        if let Some(r) = wanted {
            self.leaving.set(None);
            self.go(r);
        }
    }

    /// "Keep editing": stay on the page.
    pub fn keep_editing(mut self) {
        self.leaving.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::items;

    fn page(name: &str) -> Route {
        Route::Items(items::Route::List(name.into()))
    }

    #[test]
    fn only_a_page_with_unsaved_changes_that_really_changes_asks() {
        let (here, there) = (page("articles"), page("authors"));
        assert!(must_ask(true, &here, &there));
        assert!(
            !must_ask(false, &here, &there),
            "nothing changed: no question"
        );
        assert!(
            !must_ask(true, &here, &here),
            "the same page: nowhere to go"
        );
        assert!(must_ask(true, &here, &Route::Home));
    }
}
