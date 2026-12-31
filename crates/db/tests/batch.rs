//! A batch of item writes (`ItemRepository::apply`) in the database crate itself: each write returns the key it made or
//! changed, an update or delete that reaches no row fails with "not found" naming that write's index, and a failed batch
//! commits nothing (issue #734). A single update or delete (`ItemRepository::update`, `ItemRepository::delete`) says
//! whether it reached a row and keeps its change only then (issue #531 moved both). The closest test is `only_a_live_session_one_version_behind_is_kept_by_a_raise` in
//! `raise.rs`, the other test of this crate that writes through a repository; it is about sessions, so it cannot be
//! extended. The batch tests of the services crate run against a fake store, and the merge gate's mutation testing runs
//! only the tests of the crate it mutates (here `headla-db`).

mod common;

use common::config;
use headla_core::*;
use headla_db::{Db, ItemRepository, PgItemRepository};
use serde_json::json;

const NOTES: &str = "batch_notes";

fn write(change: Change, title: Option<&str>) -> Write {
    let row = title
        .map(|t| {
            vec![(
                Field::new("title", FieldType::String),
                ColumnValue::Value(json!(t).into()),
            )]
        })
        .unwrap_or_default();
    Write {
        collection: NOTES.into(),
        change,
        row,
        refs: vec![],
        audit: Audit::new_item(&Caller::system(None), "update", NOTES),
        recalc: None,
    }
}

/// The rows of the table as (id, title), in id order.
async fn rows(db: &Db) -> Vec<(i64, String)> {
    sqlx::query_as("SELECT id::bigint, title FROM batch_notes ORDER BY id")
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// The index and kind of a failed batch, or the keys of one that committed.
async fn apply(
    items: &PgItemRepository,
    writes: &[Write],
) -> Result<Vec<Key>, (Option<usize>, String)> {
    let done = items.apply(&Caller::system(None), writes).await;
    done.map_err(|f| {
        let kind = match f.error {
            ApiError::NotFound(_) => "not found".to_string(),
            other => format!("{other:?}"),
        };
        (f.at, kind)
    })
}

/// A database in a schema of its own with the table `batch_notes` holding 1 "a" and 2 "b".
async fn notes(schema: &str) -> Db {
    let (db, _, guard) = Db::connect(&config(schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    // The activity entry of each write names its collection, which must be one Headla knows.
    for sql in [
        "CREATE TABLE batch_notes (id bigserial PRIMARY KEY, title text)",
        "INSERT INTO headla_collections (collection) VALUES ('batch_notes')",
        "INSERT INTO batch_notes (title) VALUES ('a'), ('b')",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    db
}

/// One update and one delete of an existing row, then of row 99 that is not there: what each answered, and the rows after.
async fn single_writes(items: &PgItemRepository) -> (Vec<ApiResult<bool>>, Vec<(i64, String)>) {
    let sys = Caller::system(None);
    let audit = || Audit::new_item(&sys, "update", NOTES);
    let row = write(Change::Insert(None), Some("a3")).row;
    let mut done = vec![];
    for id in [1, 99] {
        done.push(
            items
                .update(&sys, NOTES, Key::Number(id), &row, audit())
                .await,
        );
    }
    for id in [3, 99] {
        done.push(items.delete(&sys, NOTES, Key::Number(id), audit()).await);
    }
    (done, rows(&items.db).await)
}

#[tokio::test]
async fn a_batch_returns_its_keys_and_a_write_that_reaches_no_row_fails_the_whole_batch() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = notes(&format!("headla_it_batch_{}", std::process::id())).await;
    let items = PgItemRepository { db: db.clone() };
    let n = Key::Number;
    let made = apply(
        &items,
        &[
            write(Change::Insert(None), Some("c")),
            write(Change::Update(KeyRef::Known(n(1))), Some("a2")),
        ],
    )
    .await;
    let after_made = rows(&db).await;
    let missing_update = apply(
        &items,
        &[
            write(Change::Update(KeyRef::Known(n(2))), Some("b2")),
            write(Change::Update(KeyRef::Known(n(99))), Some("x")),
        ],
    )
    .await;
    let after_missing_update = rows(&db).await;
    let deleted = apply(&items, &[write(Change::Delete(KeyRef::Known(n(2))), None)]).await;
    let after_deleted = rows(&db).await;
    let missing_delete = apply(
        &items,
        &[
            write(Change::Insert(None), Some("d")),
            write(Change::Delete(KeyRef::Known(n(3))), None),
            write(Change::Delete(KeyRef::Known(n(99))), None),
        ],
    )
    .await;
    let after_missing_delete = rows(&db).await;
    let single = single_writes(&items).await;
    db.drop_schema().await;

    assert_eq!(
        made,
        Ok(vec![n(3), n(1)]),
        "the new id, then the updated id"
    );
    let (a2, b, c) = ((1, "a2".into()), (2, "b".into()), (3, "c".into()));
    assert_eq!(after_made, vec![a2.clone(), b.clone(), c.clone()]);
    assert_eq!(missing_update, Err((Some(1), "not found".into())));
    assert_eq!(
        after_missing_update, after_made,
        "the update of row 2 is undone"
    );
    assert_eq!(deleted, Ok(vec![n(2)]), "an existing row is deleted");
    assert_eq!(after_deleted, vec![a2, c]);
    assert_eq!(missing_delete, Err((Some(2), "not found".into())));
    assert_eq!(
        after_missing_delete, after_deleted,
        "the insert and the delete of row 3 are undone"
    );
    let answers = vec![Ok(true), Ok(false), Ok(true), Ok(false)];
    assert_eq!(single, (answers, vec![(1, "a3".into())]), "single writes");
}

// Closest test: `a_batch_returns_its_keys_and_a_write_that_reaches_no_row_fails_the_whole_batch` above. It is past 50 lines, and its
// table has one column; a row that is worked out from the stored item needs two.
/// Issue #95: an update that is worked out from the stored item writes what was worked out. The calculation gets the columns the write
/// holds already (the key of a linked item), and its answer is the whole row, as for a new item: what it gives such a column is stored
/// (issue #1344), or the row would contradict the fields worked out from it.
#[tokio::test]
async fn a_row_worked_out_from_the_stored_item_is_written_as_it_was_worked_out() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = notes(&format!("headla_it_batch_recalc_{}", std::process::id())).await;
    sqlx::query("ALTER TABLE batch_notes ADD COLUMN body text")
        .execute(&db.pool)
        .await
        .unwrap();
    let items = PgItemRepository { db: db.clone() };
    let text = |name: &str, value: String| {
        (
            Field::new(name, FieldType::String),
            ColumnValue::Value(json!(value).into()),
        )
    };
    let mut update = write(Change::Update(KeyRef::Known(Key::Number(1))), Some("held"));
    update.recalc = Some(Recalc::new(Default::default(), move |stored, held| {
        let was = stored.and_then(|s| s["title"].as_str()).unwrap_or("new");
        // The recalculation sees the column the write holds (issue #1038).
        let ColumnValue::Value(kept) = &held[0].1 else {
            return Err(ApiError::forbidden());
        };
        let kept = kept.as_str().unwrap_or_default();
        Ok(vec![
            text("title", "worked out".into()),
            text("body", format!("was {was}, now {kept}")),
        ])
    }));
    // Issue #1038: a new item is worked out when it runs too, and its row is what was worked out from the column it holds.
    let mut insert = write(Change::Insert(None), Some("held"));
    insert.recalc = update.recalc.clone();
    let done = apply(&items, &[update, insert]).await;
    let new: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT title, body FROM batch_notes WHERE id = 3")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    let row: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT title, body FROM batch_notes WHERE id = 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    db.drop_schema().await;
    assert_eq!(done, Ok(vec![Key::Number(1), Key::Number(3)]));
    assert_eq!(
        new,
        (Some("worked out".into()), Some("was new, now held".into()))
    );
    assert_eq!(
        row,
        (Some("worked out".into()), Some("was a, now held".into()))
    );
}
