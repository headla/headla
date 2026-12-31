//! Tells the right panel what the person has seen of the draft on this page (issue #1853): a publish is scheduled for no other draft.

use super::Editing;
use crate::app::state::AppState;
use dioxus::prelude::*;

/// Keep `AppState::seen_draft` as it is on this page, and empty once the page is left.
pub fn use_seen_in_panel(st: AppState, ed: Editing) {
    let mut told = st.seen_draft;
    use_effect(move || told.set((ed.seen_draft)()));
    use_drop(move || told.set(None));
}
