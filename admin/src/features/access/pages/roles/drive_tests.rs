//! Helpers of the tests of what a role's page does (issue #801), shared by the actions and the side panel's save: an action is driven
//! against the fake server, and what it did is read afterwards.

use crate::api::fake;
use crate::app::state::AppState;
use dioxus::prelude::ReadableExt;
use serde_json::{json, Value};
use std::future::Future;

/// What an action did: the requests it sent, the reads of the abilities it started, how often it reloaded the page's data, the
/// error messages it showed, and what the test read afterwards.
pub(super) struct Done<T> {
    pub(super) asked: Vec<(String, String)>,
    pub(super) reads: u64,
    pub(super) reloads: u64,
    pub(super) errors: Vec<String>,
    pub(super) after: T,
}

/// Run `action` with the server giving `answers`, in order.
pub(super) fn drive<T, F: Future<Output = T>>(
    answers: Vec<(u16, Value)>,
    action: impl FnOnce(AppState) -> F,
) -> Done<T> {
    for (status, body) in answers {
        fake::answer(status, body);
    }
    let done = fake::run(|st| {
        let action = action(st);
        async move {
            let after = action.await;
            let errors = st
                .toasts
                .peek()
                .iter()
                .filter(|t| t.error)
                .map(|t| t.text.clone())
                .collect();
            (
                st.abilities_reads_asked(),
                *st.version.peek(),
                errors,
                after,
            )
        }
    });
    let Some((reads, reloads, errors, after)) = done else {
        panic!("the action never finished");
    };
    let asked = fake::asked()
        .into_iter()
        .map(|a| (a.method, a.path))
        .collect();
    Done {
        asked,
        reads,
        reloads,
        errors,
        after,
    }
}

pub(super) fn ok() -> (u16, Value) {
    (204, Value::Null)
}

/// The answer to a read of the row policies: those with `ids` are of the cell `articles`, `select` of `r-1`, and one is of another cell.
pub(super) fn held(ids: &[i64]) -> (u16, Value) {
    let of = |id: i64, privilege: &str| json!({"id": id, "role": "r-1", "collection": "articles", "privilege": privilege, "name": "limits", "using": null, "check": null});
    let mut rows = vec![of(99, "update")];
    rows.extend(ids.iter().map(|id| of(*id, "select")));
    (200, json!({ "data": rows }))
}

pub(super) fn refused() -> (u16, Value) {
    let problem = json!({"status": 403, "detail": "Your role can't do this.", "code": "PERMISSION_DENIED", "errors": []});
    (403, problem)
}

pub(super) fn asked(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(m, p)| (m.to_string(), p.to_string()))
        .collect()
}

/// A change of access went through: one reload, one new read of the abilities, no error.
pub(super) fn changed<T>(d: &Done<T>) {
    assert_eq!((d.reads, d.reloads), (1, 1), "one read and one reload");
    assert!(d.errors.is_empty(), "{:?}", d.errors);
}
