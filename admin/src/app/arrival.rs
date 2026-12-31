//! Where the keyboard focus goes when a page arrives (issue #315): after a page change, after the sign-in page is drawn and after signing out,
//! on the heading of the page (the first field of a form that starts in one: sign-in, a new item); after "Save and add another", on the
//! first field of the blank form; after a save that stays, back on the page when the focus was lost; and into the right panel when a
//! row's quick look is opened with the keyboard. The page is drawn a moment after the screen changes, so the move waits for its target.

use crate::app::title::Screen;
use crate::platform::arrive::{self, Arrive};
use crate::router::Route;
use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use std::cell::RefCell;
use std::rc::Rc;

/// How long a page may take to draw its heading or field, as tries of [`STEP`] milliseconds.
const TRIES: u32 = 40;
const STEP: u32 = 50;

/// Try `go` until it says it is done or the page is out of time.
fn until_done(go: fn() -> bool) {
    spawn(async move {
        // The page is drawn a moment after the change that asks for the move.
        TimeoutFuture::new(STEP / 2).await;
        for _ in 0..TRIES {
            if go() {
                return;
            }
            TimeoutFuture::new(STEP).await;
        }
    });
}

/// Move the focus to where the page starts, once it is drawn.
pub fn arrive() {
    until_done(|| arrive::arrive(Arrive::Anywhere));
}

/// The same after a save that stays on the page: only when the focus went nowhere (a field the person was in keeps it).
pub fn arrive_if_lost() {
    until_done(|| arrive::arrive(Arrive::IfLost));
}

/// Move the focus into the right panel once it is drawn.
pub fn arrive_in_aside() {
    until_done(arrive::arrive_in_aside);
}

/// What is on the screen, as far as the focus is concerned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The first screen is still loading.
    Loading,
    /// The home address, which opens the first collection.
    Home,
    /// A page of the admin.
    Page,
    /// A page before signing in: the sign-in page, the set-up or the page of a start without an answer.
    Entry,
}

/// What a screen is.
pub fn kind_of(screen: &Screen) -> Kind {
    match screen {
        Screen::Loading => Kind::Loading,
        Screen::Page(Route::Home) => Kind::Home,
        Screen::Page(_) => Kind::Page,
        Screen::Unanswered | Screen::Setup | Screen::SignIn => Kind::Entry,
    }
}

/// Is this the first page after the app was loaded (from the address bar, a reload or a link), where the browser's own start, the skip link,
/// is left as it is? The home address that opens the first collection is part of the same arrival.
fn is_load(before: Option<Kind>, now: Kind) -> bool {
    now == Kind::Page && matches!(before, None | Some(Kind::Loading | Kind::Home))
}

/// Move the focus to where a page starts whenever `place` (what is on the screen: a page, the sign-in page) changes: for the sign-in
/// page and for every page change inside the app; a page that was loaded afresh keeps the skip link first, except a form that starts in its
/// first field. A control of the page that already has the focus keeps it. Nothing while the first screen is still loading.
pub fn use_arrival(place: String, kind: Kind) {
    let last = use_hook(|| Rc::new(RefCell::new(None::<Kind>)));
    use_effect(use_reactive!(|(place, kind)| {
        let _ = &place;
        if kind == Kind::Loading {
            return;
        }
        let before = last.replace(Some(kind));
        if is_load(before, kind) {
            until_done(|| arrive::arrive(Arrive::FieldOnly));
        } else {
            until_done(|| arrive::arrive(Arrive::NewPage));
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::{is_load, Kind};

    // The closest test is `platform::focus::tests::focus_outside_or_on_the_dialog_itself_comes_in_at_the_start_or_the_end`; it cannot be extended
    // because it is about Tab inside a dialog, and this is about which arrivals of a page leave the skip link first.
    #[test]
    fn only_the_first_page_after_the_app_is_loaded_leaves_the_skip_link_first() {
        assert!(is_load(None, Kind::Page));
        assert!(is_load(Some(Kind::Loading), Kind::Page));
        assert!(is_load(Some(Kind::Home), Kind::Page));
        // Signing in, signing out and moving between pages are arrivals.
        assert!(!is_load(Some(Kind::Entry), Kind::Home));
        assert!(!is_load(Some(Kind::Entry), Kind::Page));
        assert!(!is_load(Some(Kind::Page), Kind::Page));
        assert!(!is_load(Some(Kind::Loading), Kind::Entry));
    }
}
