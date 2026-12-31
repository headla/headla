//! The memory a change of many items takes while its list is planned (issue #1606), against real PostgreSQL. A program of its own with one
//! test, because every byte of the process counts. The closest tests, in `src/items/write/many_tests.rs`, count the writes of a list and
//! not the bytes they hold.

mod sums_common;

use headla_core::items::rules::Rule;
use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiError, Caller, FieldType};
use headla_testkit::memory::Watch;
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};
use sums_common::collections_common::collection_of;
use sums_common::{field, world};

/// The bytes of the long text, and how many items one request gives it to: 600 MB when each item holds a copy.
const LONG: usize = 2_000_000;
const ITEMS: i64 = 300;

/// `lines` (text, body; no formula and no rule), `ruled` (the same with a rule) and `sums` (a formula, and the one-to-manys `parts` of
/// `lines` and `checks` of `ruled`).
async fn collections(env: &Env) -> Caller {
    let sys = world(env, vec![field("body", FieldType::Text, None)]).await;
    let schema = &env.services.schema;
    for (name, alias) in [("lines", "parts"), ("ruled", "checks")] {
        let mut body = field("body", FieldType::Text, None);
        if name == "ruled" {
            body.rules = vec![Rule {
                action: "required".into(),
                when: "text == \"long\"".into(),
                ..Rule::default()
            }];
        }
        let mut new = collection_of(name, "number", "text", false);
        new.fields.push(body);
        schema.create_collection(new, &sys).await.unwrap();
        let request = RelationRequest {
            collection: "sums".into(),
            related: name.into(),
            field: Some("owner".into()),
            alias: Some(alias.into()),
            ..Default::default()
        };
        schema.create_relation("o2m", &request, &sys).await.unwrap();
    }
    sys
}

/// Give `data` to [`ITEMS`] items of `coll` that are not there: the whole list is planned, and its first write is refused. Returns the
/// most memory that took, in MB.
async fn planned(env: &Env, coll: &str, data: &Value, sys: &Caller) -> Option<u64> {
    let list: Vec<(String, &Value)> = (1..=ITEMS).map(|id| (id.to_string(), data)).collect();
    let watch = Watch::start();
    let done = env.services.items.update_many(coll, &list, sys).await;
    assert!(
        matches!(
            done,
            Err(ApiError::NotFound(_) | ApiError::UnknownReference(_))
        ),
        "{coll}: {done:?}"
    );
    watch.took()
}

#[tokio::test]
async fn a_long_value_given_to_many_items_is_held_once() {
    with_env(true, |env| async move {
        let sys = collections(&env).await;
        let long = "x".repeat(LONG);
        let nested = json!({"body": long, "text": "long"});
        for (coll, data) in [
            ("lines", json!({ "body": long })),
            ("ruled", json!({ "body": long })),
            // A link to an item that is not there is refused when its write runs.
            ("ruled", json!({"body": long, "owner": 99})),
            // The items a relation field makes, whose links to their owners differ.
            ("sums", json!({"parts": {"create": [nested]}})),
            ("sums", json!({"checks": {"create": [nested]}})),
        ] {
            let took = planned(&env, coll, &data, &sys).await;
            let fields: Vec<&String> = data.as_object().unwrap().keys().collect();
            println!("{coll} {fields:?}: {took:?} MB");
            if let Some(took) = took {
                assert!(took < 60, "{coll} {fields:?} took {took} MB");
            }
        }
    })
    .await;
}
