//! The export of a collection through the item service (issue #525): its rows are read a batch at a time by cursor, each batch
//! after the one before, until the last, and the CSV format comes from the registry of formats.
//!
//! The closest test is `an_export_larger_than_a_batch_has_every_row_once_in_order` (`crates/server/tests/items_export.rs`),
//! which exports the same rows over HTTP. It cannot be extended: the merge gate's mutation testing runs only the tests of the
//! crate it mutates (here `headla-services`, `items/export`). `queries.rs` holds this crate's list tests, but none of them
//! adds rows past a batch.

mod collections_common;

use collections_common::{blog, query, titled};
use futures::StreamExt;
use headla_core::{ApiError, ApiResult, Caller, MaxLimit, Query};
use headla_services::items::export::{formats, Export, BATCH};
use headla_testkit::wait::{wait_for_lock_waiters, LOCKS};
use headla_testkit::{with_env, Env};
use std::time::Duration;

#[tokio::test]
async fn an_export_reads_each_batch_after_the_last_one_until_the_end() {
    with_env(true, |env| async move {
        let bulk = format!(
            "INSERT INTO \"{}\".articles (title, views) SELECT 'Bulk ' || g, g FROM generate_series(1, {BATCH}) g",
            env.schema
        );
        sqlx::query(sqlx::AssertSqlSafe(bulk))
            .execute(&env.db.pool)
            .await
            .unwrap();
        assert!(formats::builtin().get("csv").is_some(), "CSV is a built-in format");
        assert!(formats::shared().get("csv").is_some(), "and in the shared registry");
        let (sys, items) = (Caller::system(None), &env.services.items);
        let q = query(&[("fields", "id"), ("sort", "id")]);
        let made = items.export("articles", &q, &sys, "csv").await.unwrap();
        assert_eq!(made.media_type, "text/csv; charset=utf-8");
        // At most a few chunks are taken: an export that read the first batch again and again would never end.
        let chunks: Vec<Vec<u8>> = made
            .body
            .take(5)
            .map(|chunk| chunk.unwrap())
            .collect()
            .await;
        assert_eq!(chunks.len(), 2, "the demo's 6 articles and {BATCH} more are two batches");
        let text = String::from_utf8(chunks.concat()).unwrap();
        let ids: Vec<i64> = text
            .split_terminator("\r\n")
            .skip(1)
            .map(|line| line.parse().unwrap_or(-1))
            .collect();
        let rows = BATCH as usize + 6;
        assert_eq!(ids.len(), rows, "every row once");
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "in the order of the list");
    })
    .await;
}

/// Issue #1010: an export sorted by text too long for a cursor has every row, also when the row a batch ended with is deleted before
/// the next batch is read. The closest test is `an_export_reads_each_batch_after_the_last_one_until_the_end` above; it cannot be
/// extended, because it reads the whole body at once and this one changes the table between two batches.
#[tokio::test]
async fn an_export_sorted_by_long_text_is_whole_even_when_the_row_between_two_batches_goes() {
    with_env(true, |env| async move {
        let run = |sql: String| {
            let pool = env.db.pool.clone();
            async move {
                let done = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await;
                done.unwrap().rows_affected()
            }
        };
        let table = format!("\"{}\".articles", env.schema);
        run(format!(
            "INSERT INTO {table} (title, body) SELECT 'Bulk ' || g, repeat('\u{e9}', 1500) || g FROM generate_series(1, {BATCH}) g"
        ))
        .await;
        let (sys, items) = (Caller::system(None), &env.services.items);
        let counted = query(&[("limit", "1"), ("count", "all")]);
        let (_, count) = items.list("articles", &counted, &sys).await.unwrap();
        let q = query(&[("fields", "id"), ("sort", "body")]);
        let mut body = items.export("articles", &q, &sys, "csv").await.unwrap().body;
        let mut text = String::from_utf8(body.next().await.unwrap().unwrap()).unwrap();
        let last = text.lines().last().unwrap_or_default().to_string();
        assert_eq!(run(format!("DELETE FROM {table} WHERE id = {last}")).await, 1);
        while let Some(chunk) = body.next().await {
            text.push_str(&String::from_utf8(chunk.unwrap()).unwrap());
        }
        let ids: std::collections::HashSet<&str> = text.split_terminator("\r\n").skip(1).collect();
        assert_eq!(Some(ids.len() as i64), count["all"].as_i64(), "every row once");
        assert_eq!(text.split_terminator("\r\n").count(), ids.len() + 1);
    })
    .await;
}

/// The blog with posts 1 to `posts`, of which post `linking` has `comments` comments, and an export of the posts with their comments on a
/// server whose answers hold 2 items: a batch holds 20, the linked ones included.
async fn posts_with_comments(
    env: &Env,
    posts: i64,
    (linking, comments): (i64, i64),
) -> ApiResult<Export> {
    let sys = Caller::system(None);
    blog(env, &sys).await;
    for sql in [
        format!("posts (title) SELECT 'Post ' || g FROM generate_series(1, {posts}) g"),
        format!("comments (text, post) SELECT 'c' || g, {linking} FROM generate_series(1, {comments}) g"),
    ] {
        let sql = format!("INSERT INTO \"{}\".{sql}", env.schema);
        let done = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&env.db.pool);
        done.await.unwrap();
    }
    let q = Query {
        max_limit: MaxLimit::from_text(Some("2")).unwrap(),
        ..query(&[("fields", "id,comments.text"), ("sort", "id")])
    };
    env.services.items.export("posts", &q, &sys, "csv").await
}

/// The rows of a file, without its header.
fn rows(text: &str) -> Vec<&str> {
    let lines = text.split_terminator("\r\n");
    lines.filter(|line| !line.starts_with("id,")).collect()
}

/// What exports that are not allowed or make no sense are answered, each within half of the wait for a turn: one of the notes, which nobody
/// has a right to, then those that name a wrong field to show, filter or sort by, or a value or an order the database cannot use.
async fn refusals(env: &Env) -> Vec<&'static str> {
    let (anon, sys) = (Caller::anon(), Caller::system(None));
    let mut codes = vec![];
    for (caller, coll, pair) in [
        (&anon, "notes", ("fields", "id")),
        (&sys, "articles", ("fields", "nope")),
        (&sys, "articles", ("filter[nope][_eq]", "1")),
        (&sys, "articles", ("filter[views][_eq]", "many")),
        (&sys, "articles", ("sort", "nope")),
        (&sys, "articles", ("sort", "author.name")),
    ] {
        let q = query(&[pair]);
        let made = env.services.items.export(coll, &q, caller, "csv");
        let made = tokio::time::timeout(LOCKS, made).await;
        codes.push(made.map_or("it waited", |m| m.map_or_else(|e| e.code(), |_| "exported")));
    }
    codes
}

/// Issue #1583: the reads of three exports hold their turns although nobody waits for the answers any more, because their connections are
/// still taken; the export behind them begins when they end. The closest test is
/// `an_ordinary_request_is_answered_while_more_exports_than_turns_are_slow` (`crates/api/tests/query_time.rs`), in which no client goes away.
/// Meanwhile an export that would be refused is refused at once, without a turn (issue #1680).
#[tokio::test]
async fn an_export_that_is_given_up_holds_its_turn_until_its_read_ends() {
    with_env(true, |env| async move {
        let (schema, sys) = (&env.services.schema, Caller::system(None));
        let notes = schema.create_collection(titled("notes", "number"), &sys);
        notes.await.unwrap();
        let mut lock = env
            .open_beside("LOCK TABLE articles IN ACCESS EXCLUSIVE MODE")
            .await;
        let export = || {
            let items = env.services.items.clone();
            tokio::spawn(async move {
                let q = query(&[("fields", "id")]);
                let sys = Caller::system(None);
                items.export("articles", &q, &sys, "csv").await.map(|_| ())
            })
        };
        let given_up = [export(), export(), export()];
        let first = wait_for_lock_waiters(&mut lock, 3, LOCKS).await;
        for one in &given_up {
            one.abort();
        }
        assert_eq!(
            refusals(&env).await,
            [
                "PERMISSION_DENIED",
                "PERMISSION_DENIED",
                "INVALID_QUERY_PARAMETER",
                "INVALID_QUERY_PARAMETER",
                "INVALID_QUERY_PARAMETER",
                "INVALID_QUERY_PARAMETER"
            ]
        );
        let next = export();
        tokio::time::sleep(Duration::from_secs(1)).await;
        let still = wait_for_lock_waiters(&mut lock, 3, LOCKS).await;
        lock.rollback().await.unwrap();
        assert_eq!(still, first, "no connection more");
        let next = tokio::time::timeout(LOCKS, next).await;
        assert_eq!(next.expect("its turn came").unwrap(), Ok(()));
    })
    .await;
}

/// Issue #1565: a batch whose items show more linked items than are kept at once is read in smaller ones, down to one item, and the
/// batches grow again after it, each size after four batches of the one before (issue #1632). The closest test is
/// `an_export_reads_each_batch_after_the_last_one_until_the_end` above; it cannot be extended, because its articles link one item each,
/// and its batches are the largest there are.
#[tokio::test]
async fn an_export_of_items_with_many_linked_items_is_read_in_smaller_batches() {
    with_env(true, |env| async move {
        // Post 1 with its 19 comments fills a batch.
        let made = posts_with_comments(&env, 145, (1, 19)).await.unwrap();
        let body = made.body.take(60);
        let chunks: Vec<String> = body
            .map(|chunk| String::from_utf8(chunk.unwrap()).unwrap())
            .collect()
            .await;
        let sizes: Vec<usize> = chunks.iter().map(|chunk| rows(chunk).len()).collect();
        let small = [1, 2, 4, 8, 16].map(|size| [size; 4]).concat();
        assert_eq!(sizes, [small, vec![20, 1]].concat());
        let text = chunks.concat();
        let lines = rows(&text);
        let ids: Vec<i64> = lines
            .iter()
            .filter_map(|l| l.split(',').next()?.parse().ok())
            .collect();
        assert_eq!(
            ids,
            (1..=145).collect::<Vec<i64>>(),
            "every post once, in order"
        );
        let first = lines[0];
        assert!(
            (1..=19).all(|n| first.contains(&format!("c{n}"))),
            "{first}"
        );
    })
    .await;
}

/// An item that alone links more than a batch holds is never left out or cut: the export is refused before the file starts, and a file
/// that has started breaks off with an error and without a normal end (issues #1565, #1632). The closest test is
/// `an_export_of_items_with_many_linked_items_is_read_in_smaller_batches` above; it cannot be extended, because every item of it fits.
#[tokio::test]
async fn an_export_ends_with_an_error_at_an_item_that_alone_links_too_much() {
    with_env(true, |env| async move {
        let refused = posts_with_comments(&env, 1, (1, 20)).await;
        assert!(
            matches!(&refused, Err(ApiError::TooManyItems(why)) if why.contains(" 20 items")),
            "{refused:?}"
        );
    })
    .await;
    with_env(true, |env| async move {
        // Post 30 is in the second batch, which is read in smaller ones up to the post before it.
        let made = posts_with_comments(&env, 40, (30, 20)).await.unwrap();
        let chunks: Vec<_> = made.body.take(60).collect().await;
        let (last, whole) = chunks.split_last().unwrap();
        let why = last.as_ref().map(Vec::len).map_err(|e| e.to_string());
        assert_eq!(why, Err("the export could not be read to its end".into()));
        let read = whole.iter().map(|chunk| chunk.as_ref().unwrap().clone());
        let text = String::from_utf8(read.collect::<Vec<_>>().concat()).unwrap();
        let ids: Vec<i64> = rows(&text)
            .iter()
            .map(|l| l.trim_end_matches(',').parse().unwrap())
            .collect();
        assert_eq!(ids, (1..=29).collect::<Vec<i64>>(), "every post before it");
    })
    .await;
}

/// Issue #1687: items whose own texts are more than a list may answer are all in the file, read in smaller batches. The closest test is
/// `an_export_of_items_with_many_linked_items_is_read_in_smaller_batches` above; it cannot be extended, because its items are small.
#[tokio::test]
async fn an_export_of_items_with_long_texts_is_whole() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        // 70 titles of 1 MB.
        let sql = format!(
            "INSERT INTO \"{}\".posts (title) SELECT repeat('x', 1000000) FROM generate_series(1, 70)",
            env.schema
        );
        let done = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&env.db.pool);
        done.await.unwrap();
        let q = |limit: &str| query(&[("fields", "id,title"), ("sort", "id"), ("limit", limit)]);
        let items = &env.services.items;
        let list = items.list("posts", &q("70"), &sys).await;
        assert!(
            matches!(&list, Err(ApiError::TooManyItems(why)) if why.contains(" 64 MB")),
            "a list of them is refused"
        );
        assert!(items.list("posts", &q("60"), &sys).await.is_ok());
        let made = items.export("posts", &q("70"), &sys, "csv").await.unwrap();
        let mut ids: Vec<Vec<i64>> = vec![];
        let mut body = made.body.take(20);
        while let Some(chunk) = body.next().await {
            let chunk = String::from_utf8(chunk.unwrap()).unwrap();
            let lines = rows(&chunk).into_iter().map(|line| line.split_once(',').unwrap());
            let long = lines.filter(|(_, title)| title.len() == 1_000_000);
            ids.push(long.map(|(id, _)| id.parse().unwrap()).collect());
        }
        let sizes: Vec<usize> = ids.iter().map(Vec::len).collect();
        assert_eq!(sizes, [62, 8], "1,000 posts, then half of them until they fit");
        assert_eq!(ids.concat(), (1..=70).collect::<Vec<i64>>());
    })
    .await;
}
