//! `PUT /collections` through the API router of this crate (issue #490): the collections are put in a new order and folder in one
//! request, and a request that misses a collection, or comes from someone without the right, changes nothing.
//!
//! The closest test is `the_fields_routes_answer_the_fields_the_caller_sees` in `model_fields.rs`, which builds the same router for
//! `/fields`; it cannot be extended, because it must not write (the next test reads the demo data it left), and the order of the
//! collections is read back from a second request after a write.

mod common;

use common::send as call;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};

/// The collections of `GET /collections`: (name, folder), in the order the list gives them.
async fn listed(app: &axum::Router, token: &str) -> Vec<(String, Value)> {
    let (st, v) = call(app, "GET", "/collections", Some(token), "").await;
    assert_eq!(st, 200, "{v}");
    let list = v["data"].as_array().cloned().unwrap_or_default();
    list.iter()
        .map(|c| {
            (
                c["collection"].as_str().unwrap_or("").to_string(),
                c["meta"]["group"].clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn the_collections_are_put_in_a_new_order_and_folder_by_one_request() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let token = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let t = Some(token.as_str());
        let before = listed(&app, &token).await;
        assert!(before.len() >= 3, "the demo has collections: {before:?}");
        let names: Vec<String> = before.iter().map(|(n, _)| n.clone()).collect();

        // A request that misses a collection is refused and changes nothing.
        let short = json!({"collections": names[1..].iter().map(|n| json!({"collection": n})).collect::<Vec<_>>()});
        let (st, v) = call(&app, "PUT", "/collections", t, &short.to_string()).await;
        assert_eq!(st, 400, "{v}");
        assert_eq!(listed(&app, &token).await, before);

        // Someone who is not signed in may not change the order.
        let all = json!({"collections": names.iter().rev().map(|n| json!({"collection": n})).collect::<Vec<_>>()});
        let (st, _) = call(&app, "PUT", "/collections", None, &all.to_string()).await;
        assert!(st == 401 || st == 403, "anonymous: {st}");
        assert_eq!(listed(&app, &token).await, before);

        // The whole list reversed, the first collection moved into a folder: the answer and a later read both show it.
        let mut body = all.clone();
        body["collections"][0]["group"] = json!("Moved");
        let (st, v) = call(&app, "PUT", "/collections", t, &body.to_string()).await;
        assert_eq!(st, 200, "{v}");
        let now = listed(&app, &token).await;
        let reversed: Vec<&str> = names.iter().rev().map(String::as_str).collect();
        assert_eq!(now.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), reversed);
        assert_eq!(now[0].1, json!("Moved"), "the first collection is in the folder");
        let answered: Vec<&str> = v["data"].as_array().into_iter().flatten().filter_map(|c| c["collection"].as_str()).collect();
        assert_eq!(answered, reversed, "the answer lists the new order");
    })
    .await;
}
