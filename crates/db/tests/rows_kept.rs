//! A read whose rows take more memory than an answer holds ends at the row that passes the limit (issue #1687): PostgreSQL does not send the
//! rows after it, and the connections are there for the next reads.
//!
//! The closest test is `each_page_after_a_cursor_holds_the_next_rows_and_only_a_full_page_has_a_next` in `pages_after.rs`. It cannot be
//! extended: it is as long as a test may be, and its table has no policy that counts the rows PostgreSQL reads.

mod common;

use headla_core::*;
use headla_db::*;
use std::future::Future;
use std::time::Duration;

/// The posts with a text of 1 MB. As many shorter ones follow as make PostgreSQL read them by their key.
const LONG: usize = 200;

/// `long_posts`, whose policy counts each row that PostgreSQL reads for a visitor.
const POSTS: [&str; 7] = [
    "CREATE TABLE long_posts (id bigserial PRIMARY KEY, title text, body text)",
    "INSERT INTO long_posts (title, body) SELECT 'Post', repeat('x', 1000000) FROM generate_series(1, 200)",
    "INSERT INTO long_posts (title) SELECT 'Short' FROM generate_series(1, 20000)",
    "CREATE SEQUENCE rows_read; GRANT USAGE ON SEQUENCE rows_read TO headla_anon",
    "GRANT SELECT ON long_posts TO headla_anon; ALTER TABLE long_posts ENABLE ROW LEVEL SECURITY",
    "CREATE POLICY counted ON long_posts FOR SELECT TO headla_anon USING (nextval('rows_read') > 0)",
    "ANALYZE long_posts",
];

fn posts() -> Collection {
    Collection {
        collection: "long_posts".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            Field::new("body", FieldType::Text),
        ],
        ..Default::default()
    }
}

/// The first `limit` posts with `fields`, by cursor or not.
fn first(limit: usize, fields: &[&str], after: Option<Cursor>) -> Query {
    Query {
        fields: fields.iter().map(|f| f.to_string()).collect(),
        limit: limit as i64,
        after,
        ..Query::default()
    }
}

/// How many rows a read answers, or why it is refused, and how many rows PostgreSQL read for it.
type Read = (Result<usize, String>, i64);

async fn read(db: &Db, how: How<'_>) -> Read {
    let items = PgItemRepository { db: db.clone() };
    let (c, caller) = (posts(), Caller::anon());
    let snap = Snapshot {
        collections: vec![c.clone()],
        ..Default::default()
    };
    let reader = Reader {
        snap: &snap,
        caller: &caller,
    };
    let start = "ALTER SEQUENCE rows_read RESTART";
    sqlx::query(start).execute(&db.pool).await.unwrap();
    let rows = match how {
        How::List(q) => items.list(&reader, &c, q).await.map(|p| match p.found {
            Found::Rows(rows) => rows,
            other => panic!("rows: {other:?}"),
        }),
        How::Shown(fields) => {
            let keys: Vec<Key> = (1..=LONG as i64).map(Key::Number).collect();
            let keep = Keep::shown("post", Some(&c), fields, &ShownSoFar::default());
            items.by_ids(&reader, "long_posts", (&keys, &keep)).await
        }
    };
    all_ended(db).await;
    let count = "SELECT last_value FROM rows_read";
    let count = sqlx::query_scalar(count).fetch_one(&db.pool).await.unwrap();
    let rows = rows.map(|rows| rows.len()).map_err(|e| match e {
        ApiError::TooManyItems(why) => why,
        other => panic!("rows or a refusal: {other:?}"),
    });
    (rows, count)
}

/// Wait until PostgreSQL sends no more posts, however the read of them ended: its number of rows is the last one then.
async fn all_ended(db: &Db) {
    let sending = "SELECT EXISTS (SELECT FROM pg_stat_activity WHERE datname = current_database()
        AND state = 'active' AND pid <> pg_backend_pid() AND query LIKE '%FROM \"long_posts\"%')";
    for _ in 0..200 {
        let still: bool = sqlx::query_scalar(sending)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        if !still {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("PostgreSQL still sends posts after ten seconds");
}

/// A list, or the posts that a field shows in others.
enum How<'a> {
    List(&'a Query),
    Shown(&'a [String]),
}

/// The read was refused, with `word` in the reason, long before PostgreSQL had read the last row.
fn ended_half_way(read: &Read, word: &str) {
    let (Err(why), count) = read else {
        panic!("200 MB are answered: {read:?}");
    };
    assert!(why.contains(" 64 MB") && why.contains(word), "{why}");
    // PostgreSQL is some rows ahead: those on their way.
    assert!(
        (64..150).contains(count),
        "{count} of {LONG} rows were read"
    );
}

#[tokio::test]
async fn a_read_of_too_much_text_ends_before_the_last_row() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_kept_{}", std::process::id());
    let connected = Db::connect(&common::config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    for sql in POSTS {
        sqlx::raw_sql(sql).execute(&db.pool).await.unwrap();
    }
    let mut refused = vec![];
    // More refused reads than there are connections.
    for n in 0..=POOL_SIZE {
        let after = (n % 2 == 1).then_some(Cursor::Start);
        let every = first(LONG, &["*"], after);
        refused.push(read(&db, How::List(&every)).await);
    }
    let body = ["body".to_string()];
    let shown = read(&db, How::Shown(&body)).await;
    let mut whole = vec![];
    for after in [None, Some(Cursor::Start)] {
        for q in [
            first(LONG, &["title"], after.clone()),
            first(60, &["*"], after),
        ] {
            whole.push(read(&db, How::List(&q)).await.0);
        }
    }
    whole.push(read(&db, How::Shown(&["title".to_string()])).await.0);
    db.drop_schema().await;
    for read in &refused {
        ended_half_way(read, "\"limit\"");
    }
    ended_half_way(&shown, "\"post\"");
    let (all, few) = (Ok(LONG), Ok(60));
    assert_eq!(whole, [all.clone(), few.clone(), all.clone(), few, all]);
}

/// How many entries a list answers, or why it is refused, and how many connections the pool gave up for it.
async fn entries<T>(db: &Db, list: impl Future<Output = ApiResult<Vec<T>>>) -> Entries {
    // The pool has all its connections, so the list opens no other.
    let mut every = vec![];
    for _ in 0..POOL_SIZE {
        every.push(db.pool.acquire().await.unwrap());
    }
    drop(every);
    let found = list.await.map(|rows| rows.len());
    if let Err(e) = &found {
        assert_eq!((e.status(), e.code()), (400, "INVALID_QUERY_PARAMETER"));
    }
    let given_up = POOL_SIZE - db.pool.size();
    (found.map_err(|e| e.to_string()), given_up)
}

type Entries = (Result<usize, String>, u32);

/// The entries of the activity and the versions of an item are counted while they are read too (issue #1723). The closest test is
/// `a_read_of_too_much_text_ends_before_the_last_row` above. It cannot be extended: it is as long as a test may be, and the system tables
/// have no policy that counts the rows PostgreSQL reads. That the read ended before its last row is seen by its connection, which the pool
/// gives up only then.
#[tokio::test]
async fn a_list_of_entries_with_long_texts_is_refused_and_a_smaller_one_answered() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("entries").await;
    // 100 entries and 100 versions of 1 MB each.
    for sql in [
        "INSERT INTO headla_collections (collection) VALUES ('notes')",
        "INSERT INTO headla_activity (action, collection, item, after)
         SELECT 'update', 'notes', '1', jsonb_build_object('body', repeat('x', 1000000)) FROM generate_series(1, 100)",
        "INSERT INTO headla_revisions (collection, item, item_key, version, action, data)
         SELECT 'notes', 1, '1', n, 'update', jsonb_build_object('body', repeat('x', 1000000)) FROM generate_series(1, 100) n",
    ] {
        sqlx::raw_sql(sql).execute(&db.pool).await.unwrap();
    }
    let activity = PgActivityRepository { db: db.clone() };
    let revisions = PgRevisionRepository { db: db.clone() };
    let newest = |limit| ActivityQuery {
        limit,
        ..Default::default()
    };
    let (mut refused, mut answered) = (vec![], vec![]);
    for limit in [100, -1] {
        refused.push(entries(&db, activity.list(&newest(limit))).await);
    }
    refused.push(entries(&db, revisions.list("notes", Key::Number(1), 100, 0)).await);
    answered.push(entries(&db, activity.list(&newest(60))).await);
    answered.push(entries(&db, revisions.list("notes", Key::Number(1), 60, 40)).await);
    db.drop_schema().await;
    for (why, given_up) in &refused {
        let why = why.as_ref().expect_err("100 MB are answered");
        assert!(why.contains(" 64 MB") && why.contains("\"limit\""), "{why}");
        assert_eq!(*given_up, 1, "the rest of the entries is not read");
    }
    assert_eq!(answered, [(Ok(60), 0), (Ok(60), 0)]);
}
