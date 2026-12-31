//! A write of a batch that fails is said as that write on its own would say it (issue #734). It has the collection, the policies and the
//! writer of `at_the_field_tests.rs`, which has no room for it under 300 lines.

use super::at_the_field_tests::{policy, refused, ruled, writer};
use headla_core::*;
use serde_json::json;

/// Why a batch whose write `change` failed with `error` did not commit, as the writer is told; article 1 is stored and the writer may
/// read, add, change and delete articles under `policies` (issue #734). The articles leave the schema after the batch is planned, so
/// every answer shows that the refusal is built from the snapshot the batch was planned and checked with (issue #813).
async fn in_batch(policies: Vec<RowPolicy>, change: Change, row: Row, error: ApiError) -> ApiError {
    let grants = ["select", "insert", "update", "delete"]
        .iter()
        .map(|p| crate::testing::grant("writer", "articles", p, "allow"))
        .collect();
    let (s, f) = crate::testing::services(ruled(grants, policies));
    if let Ok(mut rows) = f.items.rows.lock() {
        let stored = json!({"id": 1, "title": "t", "author": 2});
        rows.push((
            "articles".into(),
            Key::Number(1),
            stored.as_object().cloned().unwrap_or_default(),
        ));
    }
    let Ok(a) = crate::shared::crud::CrudService::access(&s.items).await else {
        panic!("the engine did not build");
    };
    let mut b = super::graph::Batch::new(a, &writer(), 0);
    if let Ok(mut live) = f.snap.snap.lock() {
        live.collections.clear();
    }
    b.push(Write {
        collection: "articles".into(),
        change,
        row,
        refs: vec![],
        audit: Audit::new_item(&writer(), "update", "articles"),
        recalc: None,
    })
    .unwrap();
    s.items.refused_in_batch(&b, Failed::at(0, error)).await
}

/// A change of a batch that reached no row, or that a row policy refused, is said as that write on its own would say it (issue
/// #734), never as the raw error of the database.
#[tokio::test]
async fn a_write_of_a_batch_is_refused_as_it_would_be_on_its_own() {
    let missing = || ApiError::not_found("Item not found.");
    let own = |privilege| vec![policy("writer", "articles", privilege, "author")];
    let ruled = ApiError::ForbiddenBecause(
        r#"Not allowed by the row policies of your role: "own"."#.into(),
    );
    for privilege in ["update", "delete"] {
        let change = |id| match privilege {
            "update" => Change::Update(KeyRef::Known(Key::Number(id))),
            _ => Change::Delete(KeyRef::Known(Key::Number(id))),
        };
        // Article 1 can be read, so a change that reached it was held back by the row policies.
        let held = in_batch(own(privilege), change(1), vec![], missing()).await;
        assert_eq!(held, ruled, "{privilege} of a readable item");
        let gone = in_batch(own(privilege), change(99), vec![], missing()).await;
        assert_eq!(gone, missing(), "{privilege} of a missing item");
    }
    let title = vec![(
        Field::new("title", FieldType::String),
        ColumnValue::Value(json!("t").into()),
    )];
    let added = in_batch(own("insert"), Change::Insert(None), title, refused()).await;
    assert!(
        matches!(&added, ApiError::Invalid(l) if l.first().is_some_and(|e| e.field == "author")),
        "the refusal is said at the empty field: {added:?}"
    );
}
