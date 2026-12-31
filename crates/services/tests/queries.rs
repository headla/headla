//! Item queries against PostgreSQL: search, sort, paging, counts,
//! aggregates, relational fields and errors from the database.

mod collections_common;

use collections_common::query;
use headla_core::{ApiError, Caller, Cursor, Key, Query};
use headla_testkit::with_env;
use serde_json::{json, Value};

fn column(data: &Value, k: &str) -> Vec<Value> {
    data.as_array()
        .unwrap()
        .iter()
        .map(|r| r[k].clone())
        .collect()
}

#[tokio::test]
async fn search_sort_page_and_count() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let items = &env.services.items;
        let q = query(&[
            ("search", "guide"),
            ("sort", "-views"),
            ("fields", "title,views"),
            ("count", "*"),
        ]);
        let (data, count) = items.list("articles", &q, &sys).await.unwrap();
        assert_eq!(count, json!({"all": 6, "matching": 0}));
        assert!(
            data.as_array().unwrap().is_empty(),
            "search matches text columns, not JSON tags"
        );
        let q = query(&[
            ("sort", "-views"),
            ("fields", "views"),
            ("limit", "2"),
            ("page", "2"),
        ]);
        let (data, _) = items.list("articles", &q, &sys).await.unwrap();
        assert_eq!(column(&data, "views"), vec![json!(922), json!(77)]);
        let q = query(&[("search", "1840"), ("fields", "slug")]);
        let (data, _) = items.list("articles", &q, &sys).await.unwrap();
        assert_eq!(column(&data, "slug"), vec![json!("getting-started")]);
        let q = query(&[("sort", "title"), ("fields", "title"), ("limit", "1")]);
        let (data, _) = items.list("articles", &q, &sys).await.unwrap();
        assert_eq!(
            column(&data, "title"),
            vec![json!("Filtering and sorting items")]
        );
    })
    .await;
}

#[tokio::test]
async fn aggregates_and_relations() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let items = &env.services.items;
        let q = query(&[
            ("aggregate[count]", "*"),
            ("aggregate[sum]", "views"),
            ("aggregate[max]", "views"),
            ("aggregate[countDistinct]", "author"),
        ]);
        let (data, _) = items.list("articles", &q, &sys).await.unwrap();
        assert_eq!(data[0]["count"], 6);
        assert_eq!(data[0]["max"]["views"], 2310);
        assert_eq!(data[0]["countDistinct"]["author"], 3);
        let bad = items
            .list("articles", &query(&[("aggregate[sum]", "*")]), &sys)
            .await;
        assert!(matches!(bad, Err(ApiError::InvalidQuery(_))));
        let q = query(&[
            ("fields", "title,author.name,author.id"),
            ("filter[author][name][_eq]", "Petra Rowan"),
            ("sort", "id"),
        ]);
        let (data, _) = items.list("articles", &q, &sys).await.unwrap();
        assert_eq!(data.as_array().unwrap().len(), 2);
        assert_eq!(data[0]["author"], json!({"id": 3, "name": "Petra Rowan"}));
        let one = items
            .get(
                "articles",
                Key::Number(1),
                &query(&[("fields", "*,author.*")]),
                &sys,
            )
            .await
            .unwrap();
        assert_eq!(one["author"]["email"], "mara@example.com");
    })
    .await;
}

#[tokio::test]
async fn anonymous_column_grants_and_bad_input() {
    with_env(true, |env| async move {
        let anon = Caller::anon();
        let items = &env.services.items;
        let (data, _) = items
            .list("authors", &Query::default(), &anon)
            .await
            .unwrap();
        assert!(data
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a.get("email").is_none()));
        let by_email = items
            .list("authors", &query(&[("filter[email][_eq]", "x")]), &anon)
            .await;
        let refused = by_email.unwrap_err();
        let missing = "Invalid filter key \"email\" on \"authors\".";
        assert_eq!(refused.to_string(), missing, "as one that does not exist (issue #1377)");
        assert!(refused.unseen_reason().is_some_and(|why| why.contains("permission")));
        let sys = Caller::system(None);
        let bad_date = items
            .list(
                "articles",
                &query(&[("filter[published_on][_gt]", "soon")]),
                &sys,
            )
            .await;
        assert!(matches!(bad_date, Err(ApiError::InvalidQuery(_))));
        let bad_fk = items
            .create("articles", &json!({"title": "t", "author": 999}), &sys)
            .await;
        let bad_fk = bad_fk.unwrap_err();
        assert_eq!(bad_fk.code(), "UNKNOWN_REFERENCE");
        assert_eq!(bad_fk.field_errors()[0].field, "author");
        assert!(bad_fk.public_message().contains("999"), "{bad_fk}");
        // The person of an author points at the users (issue #393 review): an id that is no person is refused, in words for people.
        let nobody = "0190c5a0-0000-7000-8000-000000000000";
        let bad_user = items
            .create("authors", &json!({"name": "n", "user_id": nobody}), &sys)
            .await;
        assert!(
            matches!(&bad_user, Err(ApiError::InvalidForeignKey(m)) if m.contains(nobody) && m.contains("person") && !m.contains("headla_")),
            "{bad_user:?}"
        );
        let explicit = items
            .create("articles", &json!({"id": 50, "title": "fifty"}), &sys)
            .await
            .unwrap();
        let next = items
            .create("articles", &json!({"title": "after"}), &sys)
            .await
            .unwrap();
        assert_eq!((explicit, next), (Key::Number(50), Key::Number(51)));
    })
    .await;
}

/// The ids of a list read page by page with `after` (issue #525): `start`, then the `next` of each answer until there is none.
async fn walk(items: &headla_services::ItemService, sort: &str, limit: usize) -> Vec<Value> {
    let (sys, mut ids, mut after) = (Caller::system(None), vec![], "start".to_string());
    for _ in 0..50 {
        let pairs = [("sort", sort), ("fields", "id"), ("after", after.as_str())];
        let limit = limit.to_string();
        let q = query(&[pairs[0], pairs[1], pairs[2], ("limit", limit.as_str())]);
        let page = items.list_page("articles", &q, &sys).await.unwrap();
        let again = items.list_page("articles", &q, &sys).await.unwrap();
        let text =
            |l: &headla_services::Listed| (l.data.clone(), l.next.as_ref().map(|n| n.to_string()));
        assert_eq!(
            text(&page),
            text(&again),
            "a page read from the cache has the same next"
        );
        ids.extend(column(&page.data, "id"));
        match page.next {
            Some(next) => after = next.to_string(),
            None => return ids,
        }
    }
    panic!("{sort}: the pages never ended: {ids:?}")
}

/// The demo's six articles with bodies whose text does not fit a cursor (issue #1010): two that differ only at their end, two that
/// are equal, one of non-ASCII letters, and one with no body.
async fn long_bodies(env: &headla_testkit::Env) {
    let sql = format!(
        "UPDATE \"{}\".articles SET body = CASE id WHEN 1 THEN repeat('x', 3000) || 'b' WHEN 2 THEN repeat('x', 3000) || 'a' \
         WHEN 5 THEN repeat('\u{e9}', 1500) WHEN 6 THEN NULL ELSE repeat('Y', 5000) END",
        env.schema
    );
    let changed = sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(&env.db.pool)
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 6);
}

/// Keyset paging finds every row once, in the order of the list, whatever the sort: ascending and descending, text, a field
/// with nulls (`published_on`), a JSON field, two keys, and text too long for a cursor (issue #1010). New test because the closest one, `search_sort_page_and_count`, checks one
/// page by number; this one walks every page of many sorts and compares with the whole list.
#[tokio::test]
async fn pages_after_a_cursor_find_every_row_once_in_the_order_of_the_list() {
    with_env(true, |env| async move {
        let (sys, items) = (Caller::system(None), &env.services.items);
        long_bodies(&env).await;
        for sort in [
            "body",
            "-body",
            "status,-body",
            "-views",
            "views",
            "published_on",
            "-published_on",
            "title",
            "-title",
            "-tags",
            "status,-published_on",
            "-id",
        ] {
            let whole = query(&[("sort", sort), ("fields", "id"), ("limit", "-1")]);
            let (data, _) = items.list("articles", &whole, &sys).await.unwrap();
            let want = column(&data, "id");
            assert_eq!(want.len(), 6, "{sort}");
            for limit in [1, 2, 4, 6] {
                assert_eq!(
                    walk(items, sort, limit).await,
                    want,
                    "{sort}, {limit} a page"
                );
            }
        }
        let by_relation = query(&[("sort", "author.name"), ("after", "start")]);
        let refused = items.list_page("articles", &by_relation, &sys).await;
        assert!(matches!(refused, Err(ApiError::InvalidQuery(_))));
        let tampered = query(&[
            ("sort", "-views"),
            ("after", &Cursor::encode(&[json!("x"), json!(1)])),
        ]);
        let refused = items.list_page("articles", &tampered, &sys).await;
        assert!(
            matches!(refused, Err(ApiError::InvalidQuery(_))),
            "{refused:?}"
        );
    })
    .await;
}

/// A row the cursor names that is gone and one the caller may not read (a draft, id 3) get one and the same refusal (issue #1010), so the
/// answer does not say which rows exist. A test of its own (issue #1088): the closest one,
/// `pages_after_a_cursor_find_every_row_once_in_the_order_of_the_list`, is at the length limit of a function.
#[tokio::test]
async fn a_cursor_of_a_missing_row_and_of_an_unreadable_row_are_refused_alike() {
    with_env(true, |env| async move {
        let items = &env.services.items;
        long_bodies(&env).await;
        let long = json!("x".repeat(3_000));
        let mut told = vec![];
        for (caller, id) in [(Caller::system(None), 999), (Caller::anon(), 3)] {
            let cursor = Cursor::encode(&[long.clone(), json!(id)]);
            let q = query(&[("sort", "body"), ("after", cursor.as_str())]);
            told.push(items.list_page("articles", &q, &caller).await);
        }
        assert!(
            matches!(told[0], Err(ApiError::InvalidQuery(_))),
            "{told:?}"
        );
        assert_eq!(told[0], told[1]);
    })
    .await;
}
