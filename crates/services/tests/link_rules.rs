//! Rules on fields that show linked items and have no column (issue #1296): which rules they take, and what a lock on them lets through,
//! against real PostgreSQL.
//!
//! New file: the closest tests are in `crates/services/tests/calculated_fields.rs`, where these stood; both together are over 300 lines.

mod presets_common;
mod sums_common;

use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiResult, Caller, FieldError, FieldType, Key};
use headla_services::FieldPatch;
use headla_testkit::{with_env, Env, EDITOR_PW};
use presets_common::allow;
use serde_json::{json, Value};
use sums_common::collections_common::collection_of;
use sums_common::{add, field, get, world};

/// The fields of `sums` that show linked `lines` and have no column: a one-to-many, a many-to-many and a one-to-one without the key.
const LINKS: [(&str, &str); 3] = [("o2m", "parts"), ("m2m", "tags"), ("o2o", "single")];

/// `sums` with the fields of [`LINKS`].
async fn world_with_lines(env: &Env) -> Caller {
    let sys = world(env, vec![]).await;
    let schema = &env.services.schema;
    let lines = collection_of("lines", "number", "text", false);
    schema.create_collection(lines, &sys).await.unwrap();
    for (recipe, alias) in LINKS {
        // The one-to-one starts at the collection that holds the key.
        let (collection, related) = match recipe {
            "o2o" => ("lines", "sums"),
            _ => ("sums", "lines"),
        };
        let request = RelationRequest {
            collection: collection.into(),
            related: related.into(),
            field: (recipe != "m2m").then(|| format!("{alias}_of")),
            alias: Some(alias.into()),
            ..Default::default()
        };
        let made = schema.create_relation(recipe, &request, &sys).await;
        made.unwrap();
    }
    sys
}

/// One rule that does `action` while `a` is above 0.
fn while_a(action: &str) -> FieldPatch {
    FieldPatch {
        rules: Some(json!([{"action": action, "when": "a > 0"}])),
        ..Default::default()
    }
}

/// What a refusal says, one line for each field; empty when nothing was refused.
fn said<T>(done: ApiResult<T>) -> String {
    let bad = done.err().map(|e| e.field_errors()).unwrap_or_default();
    let line = |f: &FieldError| format!("{}: {}", f.field, f.message);
    bad.iter().map(line).collect::<Vec<_>>().join("\n")
}

// Closest test: `a_changed_formula_is_checked_beside_the_fields_it_reads` (calculated_fields.rs); its collection has no relation, which this one needs.
#[tokio::test]
async fn a_required_rule_on_linked_items_is_refused_and_an_update_without_them_still_works() {
    with_env(true, |env| async move {
        let sys = world_with_lines(&env).await;
        let schema = &env.services.schema;
        for (recipe, alias) in LINKS {
            let required = while_a("required");
            let refused = said(schema.update_field("sums", alias, &required, &sys).await);
            assert!(
                refused.starts_with(&format!("{alias}: "))
                    && refused.contains("cannot have a Required rule"),
                "{recipe}: {refused}"
            );
            schema
                .update_field("sums", alias, &while_a("show"), &sys)
                .await
                .unwrap();
        }
        let body = json!({"a": 1, "b": 1, "parts": [{"text": "x"}], "tags": [{"text": "y"}]});
        let id = add(&env, &body, &sys).await;
        let change = json!({"b": 2});
        let items = &env.services.items;
        items.update("sums", id, &change, &sys).await.unwrap();
        let read = get(&env, id, "c,parts.text,tags.text").await;
        assert_eq!(
            read,
            json!({"c": 3, "parts": [{"text": "x"}], "tags": [{"text": "y"}]})
        );
    })
    .await;
}

/// [`world_with_lines`] with every field of [`LINKS`] locked while `a` is above 0, the lines 1 to 4, and one item of `sums` that holds the
/// lines 1, 2 and 3; line 4 is free. A new item has nothing to protect, so it takes its links in spite of the lock.
async fn locked_item(env: &Env) -> (Caller, Key) {
    let sys = world_with_lines(env).await;
    let (schema, items) = (&env.services.schema, &env.services.items);
    for (_, alias) in LINKS {
        let lock = while_a("readonly");
        assert_eq!(
            said(schema.update_field("sums", alias, &lock, &sys).await),
            ""
        );
    }
    for text in ["x", "y", "z", "free"] {
        let line = json!({ "text": text });
        items.create("lines", &line, &sys).await.unwrap();
    }
    let body = json!({"a": 1, "b": 1, "parts": [1], "tags": [2], "single": 3});
    let id = add(env, &body, &sys).await;
    (sys, id)
}

// Closest test: the one above; it asserts which rules are saved, and with the writes of a locked field it would be over 60 lines.
/// Issue #1296: a lock on linked items is judged by the links there are: the same links pass, and nothing links or unlinks an item.
#[tokio::test]
async fn a_locked_field_of_linked_items_takes_the_same_links_and_no_other() {
    with_env(true, |env| async move {
        let (sys, id) = locked_item(&env).await;
        let items = &env.services.items;
        let write = async |body: Value| said(items.update("sums", id, &body, &sys).await);

        let same = [
            json!({"b": 2, "parts": [1], "tags": [2], "single": 3}),
            json!({"parts": [{"id": 1, "text": "new"}], "tags": [{"id": 2}], "single": {"id": 3}}),
            json!({"parts": {"link": [1]}, "tags": {"unlink": [4]}}),
            json!({"parts": {"update": [{"id": 1, "text": "newer"}]}, "tags": {}}),
            // An entry can name the field that holds the link, as long as the item stays linked, or not linked, as it is.
            json!({"parts": [{"id": 1, "parts_of": id}], "single": {"id": 3, "single_of": {"id": id, "b": 2}}}),
            json!({"parts": {"update": [{"id": 4, "parts_of": null}]}}),
            // The key as the column takes it too (issue #1606).
            json!({"parts": [{"id": 1, "parts_of": format!(" {id} ")}], "single": {"id": 3, "single_of": format!("{id}.0").parse::<f64>().unwrap()}}),
        ];
        for body in same {
            assert_eq!(write(body.clone()).await, "", "{body}");
        }
        let other = [
            ("parts", vec![json!([]), json!(null), json!([1, 4]), json!([4]), json!([1, {"text": "n"}])]),
            ("tags", vec![json!([]), json!(null), json!({"link": [4]}), json!({"unlink": [2]}), json!({"create": [{}]})]),
            ("single", vec![json!(null), json!(4), json!({"text": "n"}), json!({"id": 4})]),
            // The same through the field of the entry that holds the link.
            ("parts", vec![json!([{"id": 1, "parts_of": null}]), json!({"update": [{"id": 1, "parts_of": null}]}), json!({"update": [{"id": 4, "parts_of": id}]})]),
            ("single", vec![json!({"id": 3, "single_of": null}), json!({"id": 3, "single_of": {"a": 1, "b": 1}})]),
        ];
        for (field, values) in other {
            for value in values {
                let refused = write(json!({ field: value.clone() })).await;
                let locked = "is locked and cannot be changed right now.";
                assert!(refused.starts_with(field) && refused.ends_with(locked), "{field} {value}: {refused:?}");
            }
        }
        let read = "c,parts.id,parts.text,tags.id,single.id";
        let held = json!({"c": 3, "parts": [{"id": 1, "text": "newer"}], "tags": [{"id": 2}], "single": {"id": 3}});
        assert_eq!(get(&env, id, read).await, held);
    })
    .await;
}

// Closest test: the one above; with these writes it would be over 50 lines.
/// Issue #1296: the lock on linked items goes with its condition, judged on the item as stored.
#[tokio::test]
async fn a_lock_on_linked_items_goes_with_its_condition() {
    with_env(true, |env| async move {
        let (sys, id) = locked_item(&env).await;
        let items = &env.services.items;
        let write = async |body: Value| said(items.update("sums", id, &body, &sys).await);
        assert_ne!(write(json!({"a": 0, "parts": []})).await, "");
        assert_eq!(write(json!({"a": 0})).await, "");
        assert_eq!(
            write(json!({"parts": [], "tags": [4], "single": null})).await,
            ""
        );
        let after = json!({"parts": [], "tags": [{"id": 4}], "single": null});
        assert_eq!(get(&env, id, "parts.id,tags.id,single.id").await, after);
    })
    .await;
}

// Closest test: the one above; its caller may read everything, and it is near 60 lines.
/// Issue #1296: a locked field whose change names no link is not read, so it asks for no right on the linked items.
#[tokio::test]
async fn an_empty_change_of_locked_links_needs_no_right_to_read_them() {
    with_env(true, |env| async move {
        let sys = world_with_lines(&env).await;
        let (schema, items) = (&env.services.schema, &env.services.items);
        let lock = while_a("readonly");
        let saved = schema.update_field("sums", "parts", &lock, &sys).await;
        assert_eq!(said(saved), "");
        allow(&env, "editor", &["sums"]).await;
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let id = add(&env, &json!({"a": 1, "b": 1}), &sys).await;
        let nothing = json!({"b": 2, "parts": {}});
        items.update("sums", id, &nothing, &editor).await.unwrap();
        assert_eq!(get(&env, id, "c").await["c"], json!(3));
        let all = json!({"parts": []});
        let refused = items.update("sums", id, &all, &editor).await;
        assert!(refused.is_err(), "the links there are cannot be compared");
    })
    .await;
}

// Closest test: `a_required_rule_on_linked_items_is_refused_and_an_update_without_them_still_works` above; such rules cannot be saved there
// any more, and this one starts from a project that stores two.
/// Issue #1296: a required rule stored on two link fields before it was refused does not stop other changes, and each can be removed.
#[tokio::test]
async fn a_project_that_stores_a_required_rule_on_links_can_still_change_its_fields() {
    with_env(true, |env| async move {
        let sys = world_with_lines(&env).await;
        let schema = &env.services.schema;
        let older =
            "UPDATE headla_fields SET rules = '[{\"action\": \"required\", \"when\": \"a > 0\"}]' \
                     WHERE collection = 'sums' AND field IN ('parts', 'tags')";
        let stored = sqlx::query(older).execute(&env.db.pool).await.unwrap();
        assert_eq!(stored.rows_affected(), 2);
        env.services.ctx.written().await;

        let extra = field("extra", FieldType::String, None);
        assert_eq!(said(schema.create_field("sums", extra, &sys).await), "");
        let help = FieldPatch {
            help_text: Some("Said here.".into()),
            ..Default::default()
        };
        assert_eq!(
            said(schema.update_field("sums", "b", &help, &sys).await),
            ""
        );
        let kept = said(schema.update_field("sums", "tags", &help, &sys).await);
        assert!(kept.starts_with("tags: "), "the rule goes first: {kept}");
        assert_eq!(said(schema.delete_field("sums", "extra", &sys).await), "");
        let none = FieldPatch {
            rules: Some(json!([])),
            ..Default::default()
        };
        assert_eq!(
            said(schema.update_field("sums", "tags", &none, &sys).await),
            ""
        );
        assert_eq!(said(schema.delete_field("sums", "parts", &sys).await), "");
    })
    .await;
}
