//! Entries that are too much for one answer (issue #1723). The closest test is `people_and_roles_are_read_to_the_first_page_that_is_not_full`
//! (`pages_tests.rs`); it cannot be extended, because it is about a list that is read whole, and a refusal ends that read.

use crate::api::fake;
use crate::app::state::AppState;
use crate::features::activity::api as activity_api;
use crate::features::items::versions;
use headla_core::Key;
use serde_json::{json, Value};
use std::future::Future;

/// The answer to one request: the ids of its entries, or the code of a refusal.
type Answer<'a> = Result<&'a [i64], &'a str>;

const TOO_MUCH: Answer = Err("INVALID_QUERY_PARAMETER");

/// What `call` gives when the server gives `answers`, and the paths it asked for.
fn answered<F: Future>(
    answers: &[Answer],
    call: impl FnOnce(AppState) -> F,
) -> (F::Output, Vec<String>) {
    for answer in answers {
        match answer {
            Ok(ids) => {
                let entry = |id| {
                    json!({"id": id, "version": id, "action": "update", "created_at": "", "timestamp": "",
                           "collection": "posts", "item": "3"})
                };
                let rows: Vec<Value> = ids.iter().map(entry).collect();
                fake::answer(200, json!({ "data": rows }));
            }
            Err(code) => fake::answer(400, json!({"code": code, "detail": "Refused."})),
        }
    }
    let done = fake::run(call).expect("the list was read");
    let paths = fake::asked().into_iter().map(|a| a.path).collect();
    (done, paths)
}

/// The ids that were read, or the message of the refusal, and the `limit` and `offset` of each request.
type Read = (Result<Vec<i64>, String>, Vec<(usize, usize)>);

/// The ids of the six entries of the activity after the first ten.
fn six_after_ten(answers: &[Answer]) -> Read {
    let filter = activity_api::Filter::default();
    let (found, asked) = answered(answers, |st| async move {
        activity_api::page(st, 6, 10, Some("-user".into()), &filter).await
    });
    let paging = |path: String| {
        let paging = path.strip_prefix("/activity?sort=-user&limit=")?;
        let (limit, offset) = paging.split_once("&offset=")?;
        Some((limit.parse().ok()?, offset.parse().ok()?))
    };
    let asked = asked.into_iter().map(|p| paging(p).expect("the paging"));
    (
        found.map(|all| all.iter().map(|e| e.id).collect()),
        asked.collect(),
    )
}

#[test]
fn a_page_of_the_activity_that_is_too_much_for_one_answer_is_read_in_parts() {
    let whole = Ok(vec![1, 2, 3, 4, 5, 6]);
    // One answer holds it.
    let (found, asked) = six_after_ten(&[Ok(&[1, 2, 3, 4, 5, 6])]);
    assert_eq!((found, asked), (whole.clone(), vec![(6, 10)]));
    // Three fit, and of the next three only one at a time. An entry was added before "4" was read, so "3" comes once more.
    let (found, asked) = six_after_ten(&[
        TOO_MUCH,
        Ok(&[1, 2, 3]),
        TOO_MUCH,
        Ok(&[3]),
        Ok(&[4]),
        Ok(&[5]),
        Ok(&[6]),
    ]);
    let parts = [
        (6, 10),
        (3, 10),
        (3, 13),
        (1, 13),
        (1, 14),
        (1, 15),
        (1, 16),
    ];
    assert_eq!((found, asked), (whole, parts.to_vec()));
    // The last part is no longer than what is missing, and a list that ends is not asked for more.
    let (found, asked) = six_after_ten(&[TOO_MUCH, Ok(&[1, 2, 3]), Ok(&[4, 5])]);
    let parts = vec![(6, 10), (3, 10), (3, 13)];
    assert_eq!((found, asked), (Ok(vec![1, 2, 3, 4, 5]), parts));
}

#[test]
fn a_refusal_that_a_shorter_list_does_not_end_is_the_error() {
    // A query that is wrong is refused for one entry too.
    let (found, asked) = six_after_ten(&[TOO_MUCH, TOO_MUCH, TOO_MUCH]);
    let parts = vec![(6, 10), (3, 10), (1, 10)];
    assert_eq!((found, asked), (Err("Refused.".to_string()), parts));
    // Another refusal has nothing to do with the length.
    let (found, asked) = six_after_ten(&[Err("PERMISSION_DENIED")]);
    assert_eq!((found, asked), (Err("Refused.".to_string()), vec![(6, 10)]));
}

#[test]
fn the_versions_and_the_history_of_an_item_are_read_in_parts_too() {
    let answers = [TOO_MUCH, Ok(&[9, 8][..]), Ok(&[7][..])];
    let path = |list: &'static str| {
        let paging = ["limit=4&offset=0", "limit=2&offset=0", "limit=2&offset=2"];
        paging.map(|p| format!("{list}{p}")).to_vec()
    };
    let (versions, asked) = answered(&answers, |st| {
        versions::api::revisions(st, "posts", Key::Number(3), 4)
    });
    let ids: Vec<i64> = versions.unwrap().iter().map(|v| v.id).collect();
    assert_eq!(ids, [9, 8, 7]);
    assert_eq!(asked, path("/items/posts/3/revisions?"));
    let (changes, asked) = answered(&answers, |st| {
        activity_api::history(st, "posts", Key::Number(3), 4)
    });
    let ids: Vec<i64> = changes.unwrap().iter().map(|e| e.id).collect();
    assert_eq!(ids, [9, 8, 7]);
    assert_eq!(asked, path("/activity?collection=posts&item=3&"));
}
