//! Index names from before a rename gave them again (issue #1857): `posts` renamed to `articles` kept the index named after `posts`, so
//! the key that was free was not free for an index. A rename gives every index its own name first, and so does the next start.
//!
//! The closest test is `after_a_rename_the_old_keys_are_free_and_each_collection_keeps_its_own` in `long_keys.rs`: it renames with the code of
//! today, which leaves no old name behind, and it would pass 300 lines with these cases.

mod common;
#[path = "common/schema.rs"]
mod schema;

use headla_core::model::index::index_name;
use headla_core::model::rename::{apply, Change};
use headla_core::{ApiResult, Audit, Caller, Collection, Field, FieldType};
use headla_db::{ddl, Db, PgSchemaRepository, SchemaRepository};
use sqlx::AssertSqlSafe;

fn audit() -> Audit {
    Audit::new(&Caller::system(None), "update", "collections", "stale")
}

/// The name of the index on `field` of `coll`.
fn named(coll: &str, field: &str) -> String {
    index_name(coll, &[field.to_string()])
}

/// The collection `name` with an index on each of `fields`.
async fn make(db: &Db, name: &str, fields: &[&str]) -> ApiResult<()> {
    let indexed = |f: &&str| Field {
        index: true,
        ..Field::new(f, FieldType::String)
    };
    let mut all = vec![Field::primary_key()];
    all.extend(fields.iter().map(indexed));
    let c = Collection {
        collection: name.into(),
        fields: all,
        ..Default::default()
    };
    let repo = PgSchemaRepository { db: db.clone() };
    repo.create_collection(&c, audit()).await
}

/// The index `now` of `coll` is called `old` again, as a rename left it before.
async fn call(db: &Db, coll: &str, now: &str, old: &str) {
    let rename = sqlx::query(AssertSqlSafe(ddl::rename_index(now, old)));
    rename.execute(&db.pool).await.unwrap();
    let row = "UPDATE headla_indexes SET name = $3 WHERE collection = $1 AND name = $2";
    let row = sqlx::query(row).bind(coll).bind(now).bind(old);
    assert_eq!(row.execute(&db.pool).await.unwrap().rows_affected(), 1);
}

async fn rename(db: &Db, change: Change) -> ApiResult<()> {
    let repo = PgSchemaRepository { db: db.clone() };
    let after = apply(&db.load_snapshot().await?, &change, None, 0);
    repo.rename(&change, &after, None, audit()).await
}

/// `collection.field name` of every index PostgreSQL has on a collection, and the same of the rows that record them; both in order.
async fn indexes(db: &Db) -> [Vec<String>; 2] {
    let catalogue = "SELECT t.relname || '.' || a.attname || ' ' || i.relname FROM pg_index x
         JOIN pg_class i ON i.oid = x.indexrelid JOIN pg_class t ON t.oid = x.indrelid
         JOIN pg_attribute a ON a.attrelid = t.oid AND a.attnum = x.indkey[0]
         JOIN headla_collections c ON c.collection = t.relname
         WHERE t.relnamespace = current_schema()::regnamespace AND NOT x.indisprimary AND i.relname NOT LIKE 'headla\\_%'
         ORDER BY 1";
    let recorded =
        "SELECT collection || '.' || fields[1] || ' ' || name FROM headla_indexes ORDER BY 1";
    let mut found = [vec![], vec![]];
    for (sql, rows) in [catalogue, recorded].into_iter().zip(&mut found) {
        *rows = sqlx::query_scalar(sql).fetch_all(&db.pool).await.unwrap();
        rows.sort();
    }
    found
}

/// What [`indexes`] finds when each of these has its own name.
fn own(all: &[(&str, &str)]) -> [Vec<String>; 2] {
    let line = |(c, f): &(&str, &str)| format!("{c}.{f} {}", named(c, f));
    let mut lines: Vec<String> = all.iter().map(line).collect();
    lines.sort();
    [lines.clone(), lines]
}

#[tokio::test]
async fn a_rename_takes_a_name_that_an_index_kept_from_an_older_rename() {
    let Some(db) = schema::schema("stale_rename").await else {
        return;
    };
    make(&db, "articles", &["title"]).await.unwrap();
    make(&db, "pages", &["title", "z"]).await.unwrap();
    // `posts` became `articles`, and in `pages` the field `x` became `title`; both indexes kept their names.
    let (of_articles, of_posts) = (named("articles", "title"), named("posts", "title"));
    call(&db, "articles", &of_articles, &of_posts).await;
    let (of_title, of_x) = (named("pages", "title"), named("pages", "x"));
    call(&db, "pages", &of_title, &of_x).await;
    let (old, new) = ("z".into(), "x".into());
    let collection = "pages".into();
    let within = Change::Field {
        new,
        old,
        collection,
    };
    rename(&db, within).await.unwrap();
    // As at the start: the name is taken by the index of another collection.
    call(&db, "articles", &of_articles, &of_posts).await;
    let whole = Change::Collection {
        old: "pages".into(),
        new: "posts".into(),
    };
    let across = rename(&db, whole).await;
    let found = indexes(&db).await;
    db.drop_schema().await;
    across.unwrap();
    let all = [("articles", "title"), ("posts", "title"), ("posts", "x")];
    assert_eq!(found, own(&all));
}

#[tokio::test]
async fn a_start_gives_every_index_its_own_name_also_when_two_have_each_others() {
    let Some(db) = schema::schema("stale_start").await else {
        return;
    };
    make(&db, "articles", &["title", "a", "b"]).await.unwrap();
    let (of_articles, of_posts) = (named("articles", "title"), named("posts", "title"));
    call(&db, "articles", &of_articles, &of_posts).await;
    // `a` became `t`, `b` became `a` and `t` became `b`: the two indexes have each other's name.
    let (a, b) = (named("articles", "a"), named("articles", "b"));
    call(&db, "articles", &a, "between").await;
    call(&db, "articles", &b, &a).await;
    call(&db, "articles", "between", &b).await;
    let again = common::another_process(&db).await;
    let started = indexes(&again).await;
    // Each has its entry in the activity, once: the next start finds nothing to do.
    common::another_process(&db).await.pool.close().await;
    let entries = "SELECT item FROM headla_activity WHERE action = 'update' AND collection = 'indexes' ORDER BY item";
    let entries: Vec<String> = sqlx::query_scalar(entries)
        .fetch_all(&db.pool)
        .await
        .unwrap();
    // The old key is free, for its index too.
    let made = make(&again, "posts", &["title"]).await;
    again.pool.close().await;
    db.drop_schema().await;
    let all = [("articles", "title"), ("articles", "a"), ("articles", "b")];
    assert_eq!(started, own(&all));
    let mut named = all.map(|(c, f)| format!("{c}.{}", named(c, f)));
    named.sort();
    assert_eq!(entries, named);
    made.unwrap();
}
