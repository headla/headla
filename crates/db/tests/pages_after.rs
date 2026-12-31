//! A list read by cursor (`after`, issue #525) through `ItemRepository::list` in the database crate itself: each page holds the
//! rows after the cursor in the order of the list, a page that is not full has no next cursor, and the rows with no value of a
//! descending sort key come last, read as a second part when the first does not fill the page.
//!
//! The closest test is `pages_after_a_cursor_find_every_row_once_in_the_order_of_the_list` in
//! `crates/services/tests/queries.rs`, which walks the same pages through the item service. It cannot be extended: the merge
//! gate's mutation testing runs only the tests of the crate it mutates (here `headla-db`, `repositories/items/after.rs`).
//! Of this crate's own tests, `batch.rs` is the nearest (a table of items behind `PgItemRepository`), but it is about writes.

mod common;

use common::config;
use headla_core::*;
use headla_db::{Db, Found, ItemRepository, Page, PgItemRepository, Reader, Repositories};
use serde_json::{json, Value};

/// A database in a schema of its own with `paged`: ids 1 to 5 with views 5, 3, 1, null, null and bodies too long for a cursor that
/// sort the other way round (issue #1010).
async fn paged(schema: &str) -> Db {
    let (db, _, guard) = Db::connect(&config(schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    for sql in [
        "CREATE TABLE paged (id bigserial PRIMARY KEY, views bigint, body text)",
        "INSERT INTO headla_collections (collection) VALUES ('paged')",
        "INSERT INTO paged (views) VALUES (5), (3), (1), (NULL), (NULL)",
        "UPDATE paged SET body = repeat('x', 3000) || (9 - id)",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    db
}

fn collection() -> Collection {
    Collection {
        collection: "paged".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("views", FieldType::Integer),
            Field::new("body", FieldType::Text),
        ],
        ..Default::default()
    }
}

/// The collection, the data model that holds it, and who reads.
fn project() -> (Collection, Snapshot, Caller) {
    let c = collection();
    let snap = Snapshot {
        collections: vec![c.clone()],
        ..Default::default()
    };
    (c, snap, Caller::system(None))
}

/// The page of the list sorted by `sort` after `after`, `limit` rows.
async fn page(
    items: &PgItemRepository,
    (sort, limit): (&str, &str),
    after: &str,
) -> ApiResult<Page> {
    let (c, snap, caller) = project();
    let reader = Reader {
        snap: &snap,
        caller: &caller,
    };
    let pairs = [("sort", sort), ("limit", limit), ("after", after)]
        .map(|(k, v)| (k.to_string(), v.to_string()));
    items.list(&reader, &c, &Query::parse(&pairs)?).await
}

/// Issue #1490: every row (`limit=-1`) of the 5 of `paged`, by cursor (`after`) and without one, on a server whose answers hold `max`
/// items, and the rows that link to the keys 1 to 5 by their `id`, at most `most` of them: how many each read answers.
async fn at_most(items: &PgItemRepository, max: &str) -> [Option<usize>; 3] {
    let (c, snap, caller) = project();
    let reader = Reader {
        snap: &snap,
        caller: &caller,
    };
    let q = Query {
        limit: -1,
        max_limit: MaxLimit::from_text(Some(max)).unwrap(),
        ..Query::default()
    };
    let by_cursor = Query {
        after: Some(Cursor::Start),
        sort: vec!["-views".into()],
        ..q.clone()
    };
    let rows = |page: ApiResult<Page>| match page {
        Ok(Page {
            found: Found::Rows(rows),
            ..
        }) => Some(rows.len()),
        Err(ApiError::InvalidQuery(_)) => None,
        other => panic!("a list or a refusal: {other:?}"),
    };
    let keys: Vec<Key> = (1..=5).map(Key::Number).collect();
    let most = Some(q.max_limit.rows(2));
    let linked = items
        .linked(&reader, "paged", ("id", most), (&keys, &Keep::whole()))
        .await;
    [
        rows(items.list(&reader, &c, &q).await),
        rows(items.list(&reader, &c, &by_cursor).await),
        linked.ok().map(|l| l.len()),
    ]
}

/// Issue #1490: how many rows the keys 1 to 70,000 and 1 again read, more keys than one statement of PostgreSQL binds (65,535).
async fn by_many_keys(items: &PgItemRepository) -> ApiResult<usize> {
    let (_, snap, caller) = project();
    let reader = Reader {
        snap: &snap,
        caller: &caller,
    };
    let keys: Vec<Key> = (1..=70_000).chain([1]).map(Key::Number).collect();
    let rows = items
        .by_ids(&reader, "paged", (&keys, &Keep::whole()))
        .await?;
    Ok(rows.len())
}

/// Issue #1632: the rows of `paged` whose `views` are one of 70,000 numbers and 1 again, at most `most` of them: their ids. The views
/// 1 to 5 lie on both sides of the first 10,000 keys, so the rows come from two statements.
async fn linked_by_many(items: &PgItemRepository, most: Option<u64>) -> ApiResult<Vec<i64>> {
    let (_, snap, caller) = project();
    let reader = Reader {
        snap: &snap,
        caller: &caller,
    };
    let keys: Vec<Key> = (-9_997..60_003).chain([1]).map(Key::Number).collect();
    let rows = items
        .linked(&reader, "paged", ("views", most), (&keys, &Keep::whole()))
        .await?;
    let id = |row: &Item| pk(row).and_then(Key::number);
    Ok(rows.iter().filter_map(id).collect())
}

/// Each page of the list sorted by `sort`, `limit` rows a page, from `start` on: its ids and whether it has a next cursor.
async fn walk(items: &PgItemRepository, sort: &str, limit: &str) -> Vec<(Vec<i64>, bool)> {
    let (mut pages, mut after) = (vec![], "start".to_string());
    for _ in 0..10 {
        let page = page(items, (sort, limit), &after).await.unwrap();
        let Found::Rows(rows) = page.found else {
            panic!("a list reads rows")
        };
        let ids = rows
            .iter()
            .filter_map(|r| r.get("id").and_then(Value::as_i64));
        pages.push((ids.collect(), page.next.is_some()));
        match page.next {
            Some(next) => after = next.to_string(),
            None => return pages,
        }
    }
    panic!("{sort}, {limit} a page: the pages never ended: {pages:?}")
}

/// Issue #1490: the actions of the whole activity list (`limit=-1`), sorted by them, on a server whose answers hold `max` entries.
async fn activity(db: &Db, max: &str) -> Option<Vec<String>> {
    let q = ActivityQuery {
        limit: -1,
        max_limit: MaxLimit::from_text(Some(max)).unwrap(),
        sort: vec!["action".into()],
        ..Default::default()
    };
    match Repositories::postgres(db).activity.list(&q).await {
        Ok(list) => Some(list.into_iter().map(|a| a.action).collect()),
        Err(ApiError::InvalidQuery(_)) => None,
        Err(other) => panic!("a list or a refusal: {other:?}"),
    }
}

#[tokio::test]
async fn each_page_after_a_cursor_holds_the_next_rows_and_only_a_full_page_has_a_next() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = paged(&format!("headla_it_after_{}", std::process::id())).await;
    let items = PgItemRepository { db: db.clone() };
    let by_two = walk(&items, "-views", "2").await;
    let by_five = walk(&items, "-views", "5").await;
    let all = walk(&items, "-views", "-1").await;
    let by_body = walk(&items, "body", "2").await;
    // A cursor that names its row by the key: a row that is not there, and a key of another kind than the collection's.
    let long = json!("x".repeat(3_000));
    let mut refused = vec![];
    for key in [json!(99), json!("home")] {
        let cursor = Cursor::encode(&[long.clone(), key]);
        refused.push(page(&items, ("body", "2"), &cursor).await);
    }
    let (fits, too_many) = (at_most(&items, "5").await, at_most(&items, "4").await);
    let many = by_many_keys(&items).await;
    let logged = "INSERT INTO headla_activity (action, collection, item) VALUES ('a', 'paged', '1'), ('b', 'paged', '2')";
    sqlx::query(logged).execute(&db.pool).await.unwrap();
    let entries = (activity(&db, "2").await, activity(&db, "1").await);
    db.drop_schema().await;
    assert_eq!(entries, (Some(vec!["a".into(), "b".into()]), None));
    assert_eq!(many, Ok(5), "each row once, however many keys");
    assert_eq!(fits, [Some(5), Some(5), Some(2)]);
    assert_eq!(too_many, [None, None, Some(2)], "refused, never cut");
    assert_eq!(
        by_body,
        vec![(vec![5, 4], true), (vec![3, 2], true), (vec![1], false)],
        "text too long for a cursor: each page still starts after the last row of the page before"
    );
    for answer in refused {
        assert!(
            matches!(answer, Err(ApiError::InvalidQuery(_))),
            "{answer:?}"
        );
    }

    assert_eq!(
        by_two,
        vec![(vec![1, 2], true), (vec![3, 4], true), (vec![5], false)],
        "the second page is row 3 and then the first row without views; the last page is not full and has no next"
    );
    assert_eq!(
        by_five,
        vec![(vec![1, 2, 3, 4, 5], true), (vec![], false)],
        "a full page has a next, even when no row is left"
    );
    assert_eq!(
        all,
        vec![(vec![1, 2, 3, 4, 5], false)],
        "-1 reads every row"
    );
}

// Closest test: `each_page_after_a_cursor_holds_the_next_rows_and_only_a_full_page_has_a_next` above, which also reads by more keys than one
// statement binds. It cannot be extended: it is as long as a test may be.
#[tokio::test]
async fn the_rows_that_link_to_very_many_items_come_in_key_order_and_at_most_as_many_as_asked() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = paged(&format!("headla_it_linked_{}", std::process::id())).await;
    let items = PgItemRepository { db: db.clone() };
    let mut linked = vec![];
    for most in [None, Some(4), Some(3), Some(2), Some(1), Some(0)] {
        linked.push(linked_by_many(&items, most).await);
    }
    db.drop_schema().await;
    for every in &linked[..3] {
        assert_eq!(*every, Ok(vec![1, 2, 3]), "in the order of the keys");
    }
    let counts: Vec<usize> = linked[3..].iter().flatten().map(Vec::len).collect();
    assert_eq!(
        counts,
        [2, 1, 0],
        "at most `most` rows for all the keys together"
    );
}
