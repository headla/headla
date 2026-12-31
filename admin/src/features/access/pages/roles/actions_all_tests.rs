//! The grant that "All" sends (issue #1311): on an add or an edit it clears what is filled in, because the server keeps the presets of a
//! grant it replaces when none are named.

use super::super::drive_tests::held;
use super::*;
use crate::api::fake;
use serde_json::{json, Value};

/// Choose All for `privilege` of `r-1` on `articles`; the body of the grant request.
fn sent_by_all(privilege: &str) -> Option<Value> {
    let cell = CellKey {
        role: "r-1".into(),
        collection: "articles".into(),
        privilege: privilege.into(),
    };
    // Not `drive`: it reads the requests itself and keeps no bodies.
    for (status, body) in [(200, json!({})), held(&[])] {
        fake::answer(status, body);
    }
    fake::run(|st| choose_all_now(st, cell));
    fake::asked()
        .into_iter()
        .find(|a| a.path == "/permissions")
        .and_then(|a| a.body)
}

// Closest test: `the_levels_of_a_cell_read_the_abilities_again` in `actions_tests.rs`; it cannot be extended, because it reads only the
// paths asked and its file is at the line limit, and this reads the body of the grant.
#[test]
fn all_on_an_add_or_an_edit_clears_what_is_filled_in() {
    for privilege in ["insert", "update"] {
        let body = sent_by_all(privilege);
        assert_eq!(body.map(|b| b["presets"].clone()), Some(Value::Null));
    }
    // Any other privilege leaves them out: it has none.
    let body = sent_by_all("select");
    assert_eq!(body.map(|b| b.get("presets").is_none()), Some(true));
}
