//! The model answers to a person who may change the model but not read it (issue #743): the answer to a write and `/relations` show
//! only the caller's model view.
//!
//! The closest test is `the_fields_routes_answer_the_fields_the_caller_sees` in `model_fields.rs`, which builds the same router; it
//! cannot be extended, because it reads `/fields` as the administrator, and these tests need a role of their own that writes the
//! model. `related_column_access.rs` of the server crate sets up a writer like this one, but the merge gate's mutation run (#521)
//! runs only the tests of the crate it changes, so the handlers and DTOs of `headla-api` need a test in `headla-api`.

mod common;

use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};

/// (status, body) of `method path` with the JSON `body` (none when null), sent with `token`.
async fn call(
    app: &axum::Router,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
) -> (u16, Value) {
    let text = match body {
        Value::Null => String::new(),
        body => body.to_string(),
    };
    common::send(app, method, path, Some(token), &text).await
}

/// The administrator makes `desks` and `memos` (`text`, `secret`, a link `desk` to the desks), whose title field is `secret` and
/// with an index on `secret` and `text`; then a role that reads `text` and `desk` of the memos, may add to and change the model,
/// and may not read it. No public grant covers the new collections. Returns the administrator's token and the writer's.
async fn world(app: &axum::Router) -> (String, String) {
    let admin = common::sign_in(app, "admin@example.com", ADMIN_PW).await;
    let memos = json!({"collection": "memos", "fields": [{"field": "text", "type": "string"}, {"field": "secret", "type": "string"}]});
    let made = [
        (
            "POST",
            "/collections",
            json!({"collection": "desks", "fields": [{"field": "name", "type": "string"}]}),
        ),
        ("POST", "/collections", memos),
        (
            "POST",
            "/relations",
            json!({"kind": "m2o", "collection": "memos", "related": "desks", "field": "desk"}),
        ),
        (
            "PATCH",
            "/collections/memos",
            json!({"meta": {"title_field": "secret"}}),
        ),
        (
            "POST",
            "/indexes/memos",
            json!({"fields": ["secret", "text"]}),
        ),
        ("POST", "/roles", json!({"name": "Memo writers"})),
    ];
    let mut role = Value::Null;
    for (method, uri, body) in made {
        let (st, v) = call(app, method, uri, &admin, body).await;
        assert!(st < 300, "{method} {uri}: {v}");
        role = v["data"]["id"].clone();
    }
    let grants = [
        json!({"collection": "memos", "privilege": "select", "columns": ["text", "desk"]}),
        json!({"collection": "headla:schema", "privilege": "insert"}),
        json!({"collection": "headla:schema", "privilege": "update"}),
    ];
    for mut grant in grants {
        grant["role"] = role.clone();
        let (st, v) = call(app, "POST", "/permissions", &admin, grant.clone()).await;
        assert!(st < 300, "{grant}: {v}");
    }
    let (email, pw) = ("memos@example.com", "a writer of memos 7431");
    let person = json!({"email": email, "password": pw, "roles": [role]});
    let (st, v) = call(app, "POST", "/users", &admin, person).await;
    assert_eq!(st, 200, "{v}");
    let writer = common::sign_in(app, email, pw).await;
    (admin, writer)
}

/// A no-op change of the collection or of a field answers nothing the writer may not see: not the hidden `secret`, not as the title
/// field, not in an index. The administrator, who reads the whole model, gets them: the positive control.
#[tokio::test]
async fn a_schema_writers_no_op_change_answers_no_hidden_field() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let (admin, writer) = world(&app).await;
        for uri in ["/collections/memos", "/fields/memos/text"] {
            let (st, v) = call(&app, "PATCH", uri, &writer, json!({})).await;
            assert_eq!(st, 200, "{uri}: {v}");
            assert!(!v.to_string().contains("secret"), "{uri}: {v}");
        }
        // A change of the hidden field itself goes through and answers with no body: naming the field in the path does not show it
        // (review of #743). The same holds for a new order of the fields, which has to name `secret`.
        let (st, v) = call(&app, "PATCH", "/fields/memos/secret", &writer, json!({})).await;
        assert_eq!((st, v.to_string().contains("secret")), (204, false), "{v}");
        let (_, all) = call(&app, "GET", "/fields/memos", &admin, Value::Null).await;
        let names: Vec<Value> = all["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| f["field"].clone())
            .collect();
        let (st, v) = call(
            &app,
            "PUT",
            "/fields/memos",
            &writer,
            json!({"fields": names}),
        )
        .await;
        assert_eq!((st, v.to_string().contains("secret")), (200, false), "{v}");
        let (_, v) = call(&app, "PATCH", "/collections/memos", &admin, json!({})).await;
        assert_eq!(v["data"]["meta"]["title_field"], "secret", "{v}");
        assert!(v["data"]["indexes"].to_string().contains("secret"), "{v}");
    })
    .await;
}

/// Renaming the hidden `secret` goes through, and the renamed field is not in the answer: the writer chose the new key, but the
/// field's type and settings stay hidden (review of #743). Renaming the visible `text` answers the renamed field.
#[tokio::test]
async fn renaming_a_hidden_field_answers_no_field() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let (_, writer) = world(&app).await;
        let rename = |from: &'static str, to: &'static str| {
            let (app, writer) = (app.clone(), writer.clone());
            async move {
                let uri = format!("/fields/memos/{from}/rename");
                call(&app, "POST", &uri, &writer, json!({"to": to})).await
            }
        };
        let (st, v) = rename("secret", "hush").await;
        assert_eq!((st, v["data"]["made"].clone()), (200, Value::Null), "{v}");
        let (st, v) = rename("text", "words").await;
        assert_eq!(
            (st, v["data"]["made"]["field"].clone()),
            (200, json!("words")),
            "{v}"
        );
    })
    .await;
}

/// `memos.desk` is a field the writer reads, but the desks are hidden from it: `/relations` does not list the link, and the
/// administrator's list does.
#[tokio::test]
async fn a_relation_to_a_hidden_collection_is_not_listed() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let (admin, writer) = world(&app).await;
        let links = |v: &Value| -> Vec<String> {
            let list = v["data"].as_array().into_iter().flatten();
            list.map(|l| {
                format!(
                    "{}.{}",
                    l["collection"].as_str().unwrap_or(""),
                    l["field"].as_str().unwrap_or("")
                )
            })
            .collect()
        };
        let (st, theirs) = call(&app, "GET", "/relations", &writer, Value::Null).await;
        assert_eq!(st, 200, "{theirs}");
        assert!(
            !links(&theirs).contains(&"memos.desk".to_string()),
            "{theirs}"
        );
        let (_, all) = call(&app, "GET", "/relations", &admin, Value::Null).await;
        assert!(links(&all).contains(&"memos.desk".to_string()), "{all}");
        // The field itself is still shown to the writer, without the name of the hidden collection.
        let (st, desk) = call(&app, "GET", "/fields/memos/desk", &writer, Value::Null).await;
        assert_eq!(
            (st, desk["data"]["schema"]["foreign_key_table"].clone()),
            (200, Value::Null),
            "{desk}"
        );
    })
    .await;
}
