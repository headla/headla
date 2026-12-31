//! Issue #556: a new access token is not a change of what a page shows. Every call to the API reads the token, and a page's
//! `use_resource` follows every signal read while it runs; so a renewed token (a request found the old one expired) loaded every page
//! again, and the item form put the stored values back over what the person had just typed, with Save and its menu disabled.

use super::{AppState, Session};
use dioxus::core::NoOpMutations;
use dioxus::prelude::*;
use std::cell::Cell;

thread_local! {
    /// How many times the page's read ran.
    static RUNS: Cell<u32> = const { Cell::new(0) };
}

// The closest tests are in `people_tests.rs` (a read a picker starts); they cannot be extended, because they are about the shared
// list of people, and this is about the session every read of every page goes through. No test of the session existed before.
#[test]
fn a_renewed_access_token_does_not_load_again_what_a_page_already_read() {
    fn app() -> Element {
        let st = use_context_provider(AppState::for_test);
        // A page's read, as the item form's is: it asks the API, which takes the token.
        let _read = use_resource(move || async move {
            RUNS.with(|r| r.set(r.get() + 1));
            st.token()
        });
        rsx! {}
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild(&mut NoOpMutations);
    dom.process_events();
    assert_eq!(RUNS.with(Cell::get), 1, "the page reads once when it opens");
    dom.in_scope(ScopeId::APP, || {
        consume_context::<AppState>().save_session(Some(Session {
            access_token: "renewed".into(),
        }))
    });
    for _ in 0..3 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    assert_eq!(
        RUNS.with(Cell::get),
        1,
        "a renewed token must not run the page's read again"
    );
    // The renewed token is the one the next call takes.
    let token = dom.in_scope(ScopeId::APP, || consume_context::<AppState>().token());
    assert_eq!(token.map(|s| s.access_token), Some("renewed".into()));
}
