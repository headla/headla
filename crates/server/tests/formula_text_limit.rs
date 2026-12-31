//! A formula that would build too much text refuses the write through the API and stores nothing (issue #1228).
//!
//! The closest test is `formulas_and_rules_are_enforced_by_the_server` in `calculated_fields.rs`. It cannot be extended: that file is at
//! its size limit.

mod common;

use common::api::{as_admin, error_fields, ok};
use common::send;
use headla_testkit::with_env;
use serde_json::{json, Value};

#[tokio::test]
async fn a_write_whose_formula_builds_too_much_text_is_refused_and_stores_nothing() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let twice = json!({"field": "twice", "type": "text", "meta": {"formula": "concat(body, body)"}});
        let long = json!({"field": "long", "type": "boolean", "meta": {"formula": "size(body + body) > 10"}});
        // `note` stays empty, which does not excuse the text (`headla_core::items::expr`, `over_limit`).
        let noted = json!({"field": "noted", "type": "text", "meta": {"formula": "concat(body, body, note)"}});
        let texts = ["body", "note"].map(|field| json!({"field": field, "type": "text"}));
        let fields = json!([texts[0], texts[1], twice, long, noted]);
        let made = json!({"collection": "texts", "fields": fields});
        ok(&s, "POST", "/collections", &admin, made).await;

        let body = |bytes: usize| json!({"body": "x".repeat(bytes)});
        let refused = send(&s, "POST", "/items/texts", Some(&admin), body(40_000)).await;
        assert_eq!(refused.status, 400, "{:?}", refused.body);
        assert_eq!(error_fields(&refused.body), ["twice", "long", "noted"]);
        // The client gets the fixed sentence of every formula that fails, never the text of the engine.
        let said = refused.body["errors"][0]["message"].as_str();
        assert_eq!(
            said,
            Some("This field's formula or rule cannot be worked out for this item.")
        );
        let stored = ok(&s, "GET", "/items/texts", &admin, Value::Null).await;
        assert_eq!(stored, json!([]));

        // An update is refused the same way and leaves the item as it was.
        let short = ok(&s, "POST", "/items/texts", &admin, body(6)).await;
        let uri = format!("/items/texts/{}", short["id"].as_str().unwrap_or_default());
        let changed = send(&s, "PATCH", &uri, Some(&admin), body(40_000)).await;
        assert_eq!(changed.status, 400, "{:?}", changed.body);
        let kept = ok(&s, "GET", &uri, &admin, Value::Null).await;
        assert_eq!(kept["body"], "x".repeat(6));
        assert_eq!(kept["twice"], "x".repeat(12));
        assert_eq!(kept["long"], true);
    })
    .await;
}
