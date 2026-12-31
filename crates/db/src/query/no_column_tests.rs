//! A field with no column (a one-to-many or many-to-many) is read from other items: a filter, a sort, a search or an
//! aggregate on it is refused with a message that says so, never run as SQL on a column that is not there.

use super::*;
use headla_core::*;
use sea_query::{Expr, PostgresQueryBuilder, Query};
use serde_json::json;

fn snap() -> Snapshot {
    let mut tags = Field::new("tags", FieldType::M2m);
    tags.related_collection = Some("tags".into());
    let mut comments = Field::new("comments", FieldType::O2m);
    comments.related_collection = Some("comments".into());
    let collection = |name: &str, fields: Vec<Field>| Collection {
        collection: name.into(),
        fields,
        ..Default::default()
    };
    Snapshot {
        collections: vec![
            collection(
                "posts",
                vec![
                    Field::primary_key(),
                    Field::new("title", FieldType::String),
                    tags,
                    comments,
                ],
            ),
            collection(
                "tags",
                vec![Field::primary_key(), Field::new("name", FieldType::String)],
            ),
        ],
        ..Default::default()
    }
}

fn refused<T: std::fmt::Debug>(r: ApiResult<T>) -> bool {
    matches!(r, Err(ApiError::InvalidQuery(m)) if m.contains("other items"))
}

#[test]
fn a_filter_on_a_field_with_no_column_is_refused() {
    let s = snap();
    for filter in [
        json!({"tags": {"_eq": 1}}),
        json!({"comments": {"_is_null": true}}),
        json!({"tags": {"name": {"_eq": "x"}}}),
        json!({"_and": [{"tags": {"_eq": 1}}]}),
    ] {
        assert!(
            refused(filter_cond(&s, "posts", "t0", &filter, 0)),
            "{filter}"
        );
    }
    assert!(filter_cond(&s, "posts", "t0", &json!({"title": {"_eq": "a"}}), 0).is_ok());
}

#[test]
fn a_sort_by_a_field_with_no_column_is_refused() {
    let s = snap();
    let c = s.collection("posts").cloned().unwrap_or_default();
    for sort in ["tags", "-comments"] {
        let mut sel = Query::select();
        assert!(
            refused(apply_order(&mut sel, &c, "t0", &[sort.to_string()])),
            "{sort}"
        );
    }
}

#[test]
fn a_search_looks_only_at_columns() {
    let s = snap();
    let c = s.collection("posts").cloned().unwrap_or_default();
    let (sql, _) = Query::select()
        .expr(Expr::cust("1"))
        .cond_where(search_cond(
            &c,
            "t0",
            "rust",
            &[],
            headla_core::time::DateOrder::Ymd,
        ))
        .to_owned()
        .build(PostgresQueryBuilder);
    assert!(
        sql.contains("\"title\"") && !sql.contains("tags") && !sql.contains("comments"),
        "{sql}"
    );
}
