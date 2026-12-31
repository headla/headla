//! The sequence of a collection with number keys (issue #1851): a given key moves it up to that key, never down, also when several
//! requests give keys at the same time, and a request that is still open keeps no other from moving it.
//!
//! The closest test is `a_batch_returns_its_keys_and_a_write_that_reaches_no_row_fails_the_whole_batch` in `batch.rs`. It cannot be
//! extended: it names the keys that the database gave, and here the keys are given, by requests that overlap.

mod common;

use common::fresh;
use headla_core::*;
use headla_db::{Db, ItemRepository, PgItemRepository};
use std::time::Duration;

const NOTES: &str = "number_notes";

/// The longest wait for something that happens at once when the code is right.
const PATIENCE: Duration = Duration::from_secs(20);

/// The items of a new collection of number keys in the schema `name`.
async fn notes(name: &str) -> PgItemRepository {
    let db = fresh(name).await;
    for sql in [
        "CREATE TABLE number_notes (id bigserial PRIMARY KEY)",
        "INSERT INTO headla_collections (collection) VALUES ('number_notes')",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    PgItemRepository { db }
}

/// Make an item, with the key `id` when one is given; the key it got.
async fn make(items: &PgItemRepository, id: Option<i64>) -> Key {
    let sys = Caller::system(None);
    let audit = Audit::new_item(&sys, "create", NOTES);
    let empty = vec![];
    let made = items.insert(&sys, NOTES, &empty, id.map(Key::Number), audit);
    tokio::time::timeout(PATIENCE, made).await.unwrap().unwrap()
}

/// Remove the item `id`.
async fn remove(items: &PgItemRepository, id: i64) {
    let sys = Caller::system(None);
    let audit = Audit::new_item(&sys, "delete", NOTES);
    let gone = items.delete(&sys, NOTES, Key::Number(id), audit).await;
    assert_eq!(gone, Ok(true));
}

/// The last number the sequence gave out or was moved to.
async fn last(db: &Db) -> i64 {
    sqlx::query_scalar("SELECT last_value FROM number_notes_id_seq")
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

/// Wait until the sequence stands at `wanted`.
async fn reaches(db: &Db, wanted: i64) {
    let there = async {
        while last(db).await != wanted {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let reached = tokio::time::timeout(PATIENCE, there).await;
    assert!(reached.is_ok(), "the sequence never came to {wanted}");
}

fn skipped() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

#[tokio::test]
async fn a_given_key_moves_the_sequence_up_and_never_down() {
    if skipped() {
        return;
    }
    let items = notes("keys_up").await;
    let n = Key::Number;
    // Near keys and far ones, each followed by the next plain key.
    for (given, next) in [(1, 2), (500, 501), (90_000, 90_001), (91_001, 91_002)] {
        assert_eq!(make(&items, Some(given)).await, n(given));
        assert_eq!(make(&items, None).await, n(next));
    }
    // The largest keys are gone, and a smaller one is given: no key comes back.
    remove(&items, 91_002).await;
    remove(&items, 91_001).await;
    assert_eq!(make(&items, Some(700)).await, n(700));
    assert_eq!(make(&items, None).await, n(91_003));
    items.db.drop_schema().await;
}

#[tokio::test]
async fn keys_given_at_the_same_time_leave_the_sequence_at_the_largest() {
    if skipped() {
        return;
    }
    let items = notes("keys_at_once").await;
    let db = &items.db;
    // Nobody can write a row until this ends, so the requests below are all open at once.
    let mut held = db.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE number_notes IN SHARE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let steps = async {
        reaches(db, 70_000).await;
        held.commit().await.unwrap();
    };
    let larger = async {
        reaches(db, 50_000).await;
        // The request with 50,000 is open and waits for the table; this one passes it.
        make(&items, Some(70_000)).await
    };
    let (first, second, ()) = tokio::join!(make(&items, Some(50_000)), larger, steps);
    assert_eq!((first, second), (Key::Number(50_000), Key::Number(70_000)));
    assert_eq!(make(&items, None).await, Key::Number(70_001));
    // Many at once, the largest first.
    let many = (0..24i64).map(|n| make(&items, Some(900_000 - n * 5_000)));
    futures::future::join_all(many).await;
    assert_eq!(make(&items, None).await, Key::Number(900_001));
    db.drop_schema().await;
}
