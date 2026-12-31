//! Tests of the registry of the panel views. The closest test is `crates/core/src/registry_tests.rs` (the same rule for the server's
//! registries); this one is about the admin's views only: each id is one view, and the ids the pages ask for are all there.

use super::{shared, view};
use crate::router::{Panel, Route};

#[test]
fn every_view_has_an_id_of_its_own() {
    let ids: Vec<&str> = shared().ids().collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

#[test]
fn the_views_the_pages_ask_for_are_all_in_the_registry_and_every_view_is_asked_for() {
    // Issue #423: the ids come from one route of each kind of every feature (`Route::samples`), not from a hand-written list.
    let asked: Vec<&str> = Route::samples()
        .iter()
        .flat_map(|r| [r.panel(false), r.panel(true)])
        .filter(|p| *p != Panel::NOTHING)
        .map(Panel::id)
        .collect();
    for id in &asked {
        assert!(view(id).is_some(), "no view for `{id}`");
    }
    for id in shared().ids() {
        assert!(asked.contains(&id), "no page asks for the view `{id}`");
    }
}

#[test]
fn a_page_without_a_panel_and_an_unknown_id_have_no_view() {
    assert!(view(Panel::NOTHING.id()).is_none());
    assert!(view("no-such-panel").is_none());
}
