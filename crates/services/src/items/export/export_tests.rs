//! The columns and cells of an export (issue #525); the rows of a whole export over HTTP are in
//! `crates/server/tests/items_export.rs`.

use super::*;
use serde_json::json;

fn posts() -> Collection {
    let mut hidden = Field::new("note", FieldType::Json);
    hidden.related_collection = None;
    Collection {
        collection: "posts".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            Field::new("views", FieldType::Integer),
            hidden,
            Field::new("tags", FieldType::M2m),
        ],
        ..Default::default()
    }
}

fn q(fields: &[&str]) -> Query {
    Query {
        fields: fields.iter().map(|f| f.to_string()).collect(),
        ..Query::default()
    }
}

#[test]
fn every_field_with_a_column_for_a_star_and_numbers_are_known_by_their_type() {
    let all: Vec<(String, bool)> = columns(&posts(), &q(&["*"]))
        .into_iter()
        .map(|c| (c.path, c.numeric))
        .collect();
    let want = [
        ("id", true),
        ("title", false),
        ("views", true),
        ("note", false),
    ];
    let want: Vec<(String, bool)> = want.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    assert_eq!(
        all, want,
        "a field read from other items has no column of its own"
    );
    let picked = columns(
        &posts(),
        &q(&["views", "tags.name", "views", "secret", "author.name", "*"]),
    );
    let paths: Vec<&str> = picked.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(
        paths,
        ["views", "tags.name", "id", "title", "note"],
        "a field the caller may not read (it is not in the collection as the caller sees it) is no column"
    );
    assert!(!picked[1].numeric, "a field of another collection is text");
}

#[test]
fn a_cell_is_the_text_of_the_value_at_its_path() {
    let item = json!({"title": "A", "views": 3, "ok": true, "tags": ["a"], "author": {"name": "Mara"}, "none": null});
    assert_eq!(cell(&item, "title"), "A");
    assert_eq!(cell(&item, "views"), "3");
    assert_eq!(cell(&item, "ok"), "true");
    assert_eq!(cell(&item, "tags"), "[\"a\"]");
    assert_eq!(cell(&item, "author.name"), "Mara");
    assert_eq!(cell(&item, "none"), "");
    assert_eq!(cell(&item, "missing.deeper"), "");
    // A field of several related items (`tags.name` of a many-to-many) is the values of every one of them.
    let tagged = json!({"tags": [{"name": "news"}, {"name": null}, {"name": "rust"}], "none": []});
    assert_eq!(cell(&tagged, "tags.name"), "news, rust");
    assert_eq!(cell(&tagged, "none.name"), "");
}

#[test]
fn an_export_pages_by_cursor_from_the_start_and_refuses_an_aggregate() {
    let asked = Query {
        page: Some(4),
        offset: 9,
        limit: 5,
        count: vec!["all".into()],
        ..q(&["title"])
    };
    let batch = batch_query(&asked).unwrap();
    assert_eq!(batch.after, Some(Cursor::Start));
    assert_eq!((batch.limit, batch.page, batch.offset), (BATCH, None, 0));
    assert!(batch.count.is_empty() && batch.fields == ["title"]);
    // The export is the way to read more than an answer holds (issue #1490): only what one batch keeps is limited (issue #1565).
    assert_eq!(batch.max_limit, asked.max_limit.of_a_batch());
    assert_ne!(batch.max_limit, asked.max_limit);
    let sums = Query {
        aggregate: vec![("sum".into(), "views".into())],
        ..Query::default()
    };
    assert!(matches!(batch_query(&sums), Err(ApiError::InvalidQuery(_))));
    // A wildcard into a related item has no column (its cells would all be empty); only a plain `*` is one.
    for wild in ["author.*", "*.*", "*.name", "tags.*.name"] {
        let asked = q(&["title", wild]);
        assert!(
            matches!(batch_query(&asked), Err(ApiError::InvalidQuery(_))),
            "{wild}"
        );
    }
    assert!(batch_query(&q(&["*", "author.name"])).is_ok());
}
