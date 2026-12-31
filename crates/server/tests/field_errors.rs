//! Validation problems name the field and say why (issue #256): an empty required value is `400 VALIDATION_FAILED` with the field and the
//! reason `REQUIRED`, a taken unique value is `409 DUPLICATE_VALUE` with the field and the reason `DUPLICATE_VALUE`, a value of the wrong
//! kind has the reason `INVALID_VALUE`; each entry of `errors` has `field`, `message` and `code`, and nothing from inside the server.

mod common;

use common::{access_token, send, Answer, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The field and the reason of the first entry of `errors`.
fn entry(body: &Value) -> (Value, Value) {
    (
        body["errors"][0]["field"].clone(),
        body["errors"][0]["code"].clone(),
    )
}

async fn post(s: &Services, admin: &str, body: Value) -> Answer {
    send(s, "POST", "/items/articles", Some(admin), body).await
}

/// An empty or missing required value is `400 REQUIRED` at its field.
async fn required(s: &Services, admin: &str) -> Answer {
    let empty = post(s, admin, json!({"title": "", "slug": "field-errors-a"})).await;
    assert_eq!(
        (empty.status, empty.body["code"].clone()),
        (400, json!("VALIDATION_FAILED")),
        "{:?}",
        empty.body
    );
    assert_eq!(entry(&empty.body), (json!("title"), json!("REQUIRED")));
    let null = post(s, admin, json!({"title": null, "slug": "field-errors-b"})).await;
    assert_eq!(
        entry(&null.body),
        (json!("title"), json!("REQUIRED")),
        "{:?}",
        null.body
    );
    empty
}

/// A taken unique value is `409 DUPLICATE_VALUE` at its field, and says nothing about the database.
async fn duplicate(s: &Services, admin: &str) -> Answer {
    let made = post(
        s,
        admin,
        json!({"title": "First", "slug": "field-errors-dup"}),
    )
    .await;
    assert!(made.status < 300, "{:?}", made.body);
    let twice = post(
        s,
        admin,
        json!({"title": "Second", "slug": "field-errors-dup"}),
    )
    .await;
    assert_eq!(
        (twice.status, twice.body["code"].clone()),
        (409, json!("DUPLICATE_VALUE")),
        "{:?}",
        twice.body
    );
    assert_eq!(
        entry(&twice.body),
        (json!("slug"), json!("DUPLICATE_VALUE"))
    );
    let text = twice.body.to_string().to_lowercase();
    assert!(
        !text.contains("violates") && !text.contains("constraint"),
        "no database text: {text}"
    );
    twice
}

#[tokio::test]
async fn an_empty_required_value_and_a_taken_unique_value_name_their_field_and_their_reason() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let empty = required(&s, &admin).await;
        let twice = duplicate(&s, &admin).await;
        let wrong = post(
            &s,
            &admin,
            json!({"title": "Third", "slug": "field-errors-c", "views": "many"}),
        )
        .await;
        assert_eq!(
            entry(&wrong.body),
            (json!("views"), json!("INVALID_VALUE")),
            "{:?}",
            wrong.body
        );
        for body in [&empty.body, &twice.body, &wrong.body] {
            let first = &body["errors"][0];
            assert!(
                first["message"].as_str().is_some_and(|m| !m.is_empty()),
                "{first}"
            );
        }
    })
    .await;
}
