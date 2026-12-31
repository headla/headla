//! Which columns of a row a read keeps, and where its rows are too much (issue #1687).
//!
//! The closest test is `the_items_of_a_list_take_at_most_64_mb` (`max_limit_tests.rs`), which holds the number: it reads no rows.

use super::{Keep, Kept, ShownSoFar};
use crate::error::{ApiError, ApiResult};
use crate::items::{Cursor, Item, Query};
use crate::model::{Collection, Field, FieldType};
use serde_json::{json, Value};

/// Posts as somebody sees them who may not read their `secret`.
fn posts() -> Collection {
    Collection {
        collection: "posts".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            Field::new("body", FieldType::Text),
        ],
        ..Default::default()
    }
}

fn asking(fields: &[&str]) -> Query {
    Query {
        fields: fields.iter().map(|f| f.to_string()).collect(),
        ..Query::default()
    }
}

fn row(id: i64, body: &str) -> Item {
    let row = json!({"id": id, "title": "A", "body": body, "secret": "x".repeat(40_000_000)});
    row.as_object().cloned().unwrap_or_default()
}

/// What is kept of one row.
fn cut(keep: Keep) -> Value {
    let mut kept = Kept::new(keep);
    kept.add(row(1, "B")).unwrap();
    assert_eq!(kept.count(), 1);
    kept.into_rows().remove(0).into()
}

/// How many of the rows with these bodies are kept, and the refusal of the next one.
fn read(keep: Keep, bodies: &[usize]) -> (usize, ApiResult<()>) {
    let mut kept = Kept::new(keep);
    for (n, size) in (1..).zip(bodies) {
        if let Err(e) = kept.add(row(n, &"y".repeat(*size))) {
            return (kept.count(), Err(e));
        }
    }
    (kept.count(), Ok(()))
}

#[test]
fn a_row_keeps_its_id_and_the_fields_that_are_asked_for() {
    let c = posts();
    let answer = |fields: &[&str]| cut(Keep::answer(&c, &asking(fields)));
    let all = json!({"id": 1, "title": "A", "body": "B"});
    assert_eq!(answer(&["*"]), all, "never what the caller may not read");
    assert_eq!(answer(&["title", "*.name"]), all);
    assert_eq!(answer(&["title", "secret"]), json!({"id": 1, "title": "A"}));
    assert_eq!(answer(&["body.name"]), json!({"id": 1, "body": "B"}));
    let body = ["body".to_string()];
    let shown = Keep::shown("post", Some(&c), &body, &ShownSoFar::default());
    assert_eq!(cut(shown), json!({"id": 1, "body": "B"}));
    assert_eq!(
        cut(Keep::columns(&["title"])),
        json!({"id": 1, "title": "A"})
    );
    for whole in [
        Keep::whole(),
        Keep::shown("post", None, &body, &ShownSoFar::default()),
    ] {
        assert_eq!(cut(whole), Value::Object(row(1, "B")));
    }
}

#[test]
fn a_list_read_by_cursor_keeps_the_fields_it_is_sorted_by() {
    let by_body = Query {
        sort: vec!["-body".into()],
        ..asking(&["title"])
    };
    let by_cursor = Query {
        after: Some(Cursor::Start),
        ..by_body.clone()
    };
    let cut = |q: &Query| cut(Keep::answer(&posts(), q));
    assert_eq!(cut(&by_body), json!({"id": 1, "title": "A"}));
    assert_eq!(cut(&by_cursor), json!({"id": 1, "title": "A", "body": "B"}));
}

#[test]
fn the_row_that_passes_64_mb_ends_the_read_of_an_answer() {
    let c = posts();
    let read = |fields: &[&str], bodies: &[usize]| read(Keep::answer(&c, &asking(fields)), bodies);
    let long = 32_000_000;
    // An object of one field takes 72 bytes and 348 for its fields, and the name of this one 4: 424 for each row beside its text.
    assert_eq!(read(&["body"], &[long, long - 848]), (2, Ok(())));
    // The `id` counts when it is asked for: two bytes for its name, for each row.
    let with_id = ["id", "body"];
    assert_eq!(read(&with_id, &[long, long - 852]), (2, Ok(())));
    assert_eq!(read(&with_id, &[long, long - 851]).0, 1);
    let (kept, refused) = read(&["body"], &[long, long - 847, 1]);
    assert_eq!(kept, 1);
    assert!(
        matches!(&refused, Err(ApiError::TooManyItems(why)) if why.contains(" 64 MB")),
        "{refused:?}"
    );
    assert_eq!(read(&["title"], &[long; 3]), (3, Ok(())), "fewer fields");
    let alone = 70_000_000;
    assert_eq!(read(&["body"], &[alone]), (1, Ok(())), "one item alone");
    assert_eq!(read(&["body"], &[alone, 1]).0, 1);
}

#[test]
fn the_rows_a_field_shows_are_refused_by_its_name_and_headlas_own_work_never() {
    let body = ["body".to_string()];
    let shown = || Keep::shown("post", Some(&posts()), &body, &ShownSoFar::default());
    assert_eq!(read(shown(), &[63_000_000]), (1, Ok(())));
    let (kept, refused) = read(shown(), &[64_000_000]);
    assert_eq!(kept, 0);
    assert!(
        matches!(&refused, Err(ApiError::TooManyItems(why)) if why.contains("\"post\"")),
        "{refused:?}"
    );
    for work in [Keep::whole(), Keep::columns(&["body"])] {
        assert_eq!(read(work, &[40_000_000; 2]), (2, Ok(())));
    }
}

// Closest test: `the_rows_a_field_shows_are_refused_by_its_name_and_headlas_own_work_never`, which holds the limit of one read: here the
// reads of two fields count together (issue #1731).
#[test]
fn the_rows_that_the_fields_of_one_answer_show_count_together() {
    let body = ["body".to_string()];
    let so_far = ShownSoFar::default();
    let shown = |field: &str| Keep::shown(field, Some(&posts()), &body, &so_far);
    let long = 32_000_000;
    // Each row takes 424 bytes beside its text.
    assert_eq!(read(shown("post"), &[long]), (1, Ok(())));
    let (kept, refused) = read(shown("reply"), &[long - 1_272, 0, 1]);
    assert_eq!(kept, 2, "64 MB, and then one row more");
    assert!(
        matches!(&refused, Err(ApiError::TooManyItems(why)) if why.contains("\"reply\"")),
        "{refused:?}"
    );
    // The items of the list itself have a limit of their own.
    let answer = Keep::answer(&posts(), &asking(&["body"]));
    assert_eq!(read(answer, &[long, long - 848]), (2, Ok(())));
}

/// The entries of the activity and the versions of an item (issue #1723). The closest test is
/// `the_row_that_passes_64_mb_ends_the_read_of_an_answer` above; it cannot be extended, because its rows are cut to fields and it is as long
/// as a test may be.
#[test]
fn the_entry_that_passes_64_mb_ends_the_read_of_a_list_of_entries() {
    let read = |bodies: &[usize]| {
        let mut kept = Kept::new(Keep::entries());
        for size in bodies {
            let entry = json!({"after": "y".repeat(*size)});
            if let Err(e) = kept.add(entry.as_object().cloned().unwrap_or_default()) {
                return (kept.count(), Err(e));
            }
        }
        (kept.count(), Ok(()))
    };
    let long = 32_000_000;
    // An entry of one field takes 72 bytes and 348 for its fields, and the name of this one 5: 425 for each beside its text.
    assert_eq!(read(&[long, long - 850]), (2, Ok(())));
    let (kept, refused) = read(&[long, long - 849, 1]);
    assert_eq!(kept, 1);
    let Err(ApiError::TooManyItems(why)) = &refused else {
        panic!("{refused:?}");
    };
    for word in [" 64 MB", "\"limit\"", "\"page\"", "\"offset\""] {
        assert!(why.contains(word), "{word}: {why}");
    }
    let alone = 70_000_000;
    assert_eq!(read(&[alone]), (1, Ok(())), "one entry alone");
    assert_eq!(read(&[alone, 1]).0, 1);
}
