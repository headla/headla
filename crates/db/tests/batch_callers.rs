//! A batch of item writes as a person, and beside another writer (issue #1446): every write of the batch runs in the database role of the
//! caller, also after the activity entry of the one before it was written, and a batch that PostgreSQL ends because two writers wait for
//! each other is a conflict that changed nothing.
//!
//! Closest existing test: `a_batch_returns_its_keys_and_a_write_that_reaches_no_row_fails_the_whole_batch` (`batch.rs`). It cannot be
//! extended: it is past 50 lines and writes as the system, which no row policy holds back.

mod common;

use common::fresh;
use headla_core::*;
use headla_db::items::Reader;
use headla_db::{Db, ItemRepository, PgItemRepository};
use serde_json::json;
use std::time::Duration;

const NOTES: &str = "batch_notes";

fn update(who: &Caller, id: i64, title: &str) -> Write {
    let value = ColumnValue::Value(json!(title).into());
    Write {
        collection: NOTES.into(),
        change: Change::Update(KeyRef::Known(Key::Number(id))),
        row: vec![(Field::new("title", FieldType::String), value)],
        refs: vec![],
        audit: Audit::new(who, "update", NOTES, id.to_string()),
        recalc: None,
    }
}

/// A database in a schema of its own with the notes 1, 2 and 3, of which a signed-in person may see and change 1 and 2.
async fn notes(name: &str) -> PgItemRepository {
    let db = fresh(name).await;
    for sql in [
        "CREATE TABLE batch_notes (id bigserial PRIMARY KEY, title text)",
        "INSERT INTO headla_collections (collection) VALUES ('batch_notes')",
        "INSERT INTO batch_notes (title) VALUES ('a'), ('b'), ('c')",
        "GRANT SELECT, UPDATE ON batch_notes TO headla_authenticated",
        "ALTER TABLE batch_notes ENABLE ROW LEVEL SECURITY",
        "CREATE POLICY own ON batch_notes TO headla_authenticated USING (id < 3)",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    PgItemRepository { db }
}

/// The titles in the order of the ids, and how many activity entries and revisions there are.
async fn state(db: &Db) -> (Vec<String>, i64, i64) {
    let sql = "SELECT array_agg(title ORDER BY id), (SELECT count(*) FROM headla_activity),
         (SELECT count(*) FROM headla_revisions) FROM batch_notes";
    sqlx::query_as(sql).fetch_one(&db.pool).await.unwrap()
}

fn skipped() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

#[tokio::test]
async fn every_write_of_a_batch_runs_as_the_caller_and_leaves_its_entry() {
    if skipped() {
        return;
    }
    let items = notes("batch_person").await;
    let person = Caller {
        user: Some("ada".into()),
        roles: vec!["authenticated".into()],
        ..Caller::anon()
    };
    let hidden = [update(&person, 1, "x"), update(&person, 3, "x")];
    let refused = items.apply(&person, &hidden).await;
    let after_refused = state(&items.db).await;
    let both = [update(&person, 1, "a2"), update(&person, 2, "b2")];
    let done = items.apply(&person, &both).await;
    let after_done = state(&items.db).await;
    let mut may = vec![];
    for id in [1, 3].map(Key::Number) {
        may.push(items.can_update(&person, NOTES, id).await);
        may.push(items.can_delete(&person, NOTES, id).await);
    }
    items.db.drop_schema().await;

    let refused = refused.map_err(|f| (f.at, f.error));
    let missing = ApiError::not_found("Item not found.");
    assert_eq!(refused, Err((Some(1), missing)), "row 3 stays hidden");
    let titles = |t: [&str; 3]| t.map(String::from).to_vec();
    assert_eq!(after_refused, (titles(["a", "b", "c"]), 0, 0));
    assert_eq!(done.ok(), Some(vec![Key::Number(1), Key::Number(2)]));
    assert_eq!(after_done, (titles(["a2", "b2", "c"]), 2, 2));
    let (own, hidden) = ([Ok(true), Ok(true)], [Ok(false), Ok(false)]);
    assert_eq!(may, [own, hidden].concat(), "update and delete of 1 and 3");
}

/// The decimals of the notes 1, 2 and 3 in a column `price`, which the data model knows.
async fn priced(db: &Db) {
    for sql in [
        "ALTER TABLE batch_notes ADD COLUMN price numeric",
        "INSERT INTO headla_fields (collection, field, type) VALUES ('batch_notes', 'price', 'float')",
        "UPDATE batch_notes SET price = (ARRAY[1234.50, 0.000001, 0.1234567890123456789])[id]",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
}

/// Issue #1855: the stored item a write is worked out from, its version and its activity entry hold every digit of a decimal, as text. The
/// closest test is `every_write_of_a_batch_runs_as_the_caller_and_leaves_its_entry`; it is about titles, and at the limit of its length.
#[tokio::test]
async fn a_write_worked_out_from_the_stored_item_reads_and_keeps_every_digit_as_the_caller() {
    if skipped() {
        return;
    }
    let items = notes("batch_digits").await;
    priced(&items.db).await;
    let person = Caller {
        user: Some("ada".into()),
        roles: vec!["authenticated".into()],
        ..Caller::anon()
    };
    // The title becomes the price that was read, as JSON: a text in quotes.
    let worked_out = |id| Write {
        recalc: Some(Recalc::new(Default::default(), |stored, _held| {
            let read = stored.map(|s| s["price"].to_string()).unwrap_or_default();
            let title = ColumnValue::Value(json!(read).into());
            Ok(vec![(Field::new("title", FieldType::String), title)])
        })),
        ..update(&person, id, "")
    };
    let hidden = items.apply(&person, &[worked_out(3)]).await;
    let done = items.apply(&person, &[worked_out(1), worked_out(2)]).await;
    let titles = state(&items.db).await.0;
    let sys = Caller::system(None);
    let removed = items
        .delete(
            &sys,
            NOTES,
            Key::Number(3),
            Audit::new(&sys, "delete", NOTES, "3"),
        )
        .await;
    let kept = |sql: &'static str| sqlx::query_scalar::<_, String>(sql).fetch_all(&items.db.pool);
    let versions = kept("SELECT (data -> 'price')::text FROM headla_revisions ORDER BY id").await;
    let gone = "SELECT (before -> 'price')::text FROM headla_activity WHERE action = 'delete'";
    let gone = kept(gone).await;
    items.db.drop_schema().await;

    let hidden = hidden.map_err(|f| (f.at, f.error));
    let missing = ApiError::not_found("Item not found.");
    assert_eq!(hidden, Err((Some(0), missing)), "row 3 stays hidden");
    assert_eq!(done.ok(), Some(vec![Key::Number(1), Key::Number(2)]));
    let texts = ["\"1234.50\"", "\"0.000001\""];
    assert_eq!(titles, [texts[0], texts[1], "c"]);
    assert_eq!(versions.unwrap(), texts);
    assert_eq!(removed, Ok(true));
    assert_eq!(gone.unwrap(), ["\"0.1234567890123456789\""]);
}

/// Issue #1855: an item written on its own is read, and its version kept, with every digit. The closest test is the one above; it works on
/// batches of updates and is at the limit of its length.
#[tokio::test]
async fn a_new_item_is_read_and_kept_with_every_digit() {
    if skipped() {
        return;
    }
    let items = notes("one_digits").await;
    priced(&items.db).await;
    let sys = Caller::system(None);
    let price = Field::new("price", FieldType::Float);
    let digits = "123456789012345678.123456789";
    let row = vec![(price, ColumnValue::Value(json!(digits).into()))];
    let audit = Audit::new_item(&sys, "create", NOTES);
    let made = items.insert(&sys, NOTES, &row, None, audit).await;
    let snap = items.db.load_snapshot().await.unwrap();
    let reader = Reader {
        snap: &snap,
        caller: &sys,
    };
    let read = items.get(&reader, NOTES, Key::Number(4)).await;
    let missing = items.get(&reader, NOTES, Key::Number(99)).await;
    let sql = "SELECT data ->> 'price' FROM headla_revisions WHERE jsonb_typeof(data -> 'price') = 'string'";
    let kept = sqlx::query_scalar::<_, String>(sql).fetch_all(&items.db.pool);
    let kept = kept.await;
    items.db.drop_schema().await;

    assert_eq!(made, Ok(Key::Number(4)));
    assert_eq!(read.unwrap().unwrap()["price"], digits);
    assert_eq!(missing, Ok(None));
    assert_eq!(kept.unwrap(), [digits]);
}

/// The closest test is the first one; it cannot be extended, because its person may not add a row.
#[tokio::test]
async fn a_batch_changes_and_removes_the_rows_it_made_itself() {
    if skipped() {
        return;
    }
    let items = notes("batch_made").await;
    let sys = Caller::system(None);
    let write = |change, action: &str| Write {
        change,
        audit: Audit::new_item(&sys, action, NOTES),
        ..update(&sys, 0, action)
    };
    let insert = || write(Change::Insert(None), "create");
    let writes = [
        insert(),
        insert(),
        write(Change::Update(KeyRef::Made(1)), "update"),
        write(Change::Delete(KeyRef::Made(0)), "delete"),
    ];
    let done = items.apply(&sys, &writes).await;
    let after = state(&items.db).await;
    let sql = "SELECT action || ' ' || item FROM headla_activity ORDER BY id";
    let entries = sqlx::query_scalar::<_, String>(sql).fetch_all(&items.db.pool);
    let entries = entries.await.unwrap();
    let ahead = items.apply(&sys, &writes[2..]).await;
    let after_ahead = state(&items.db).await;
    items.db.drop_schema().await;

    assert_eq!(done.ok(), Some([4, 5, 5, 4].map(Key::Number).to_vec()));
    assert_eq!(after.0, ["a", "b", "c", "update"]);
    assert_eq!(entries, ["create 4", "create 5", "update 5", "delete 4"]);
    let at = ahead.map_err(|f| f.at);
    assert_eq!(
        at,
        Err(Some(0)),
        "a write before the one that makes its row"
    );
    assert_eq!(after_ahead, after);
}

#[tokio::test]
async fn a_batch_that_waits_in_a_circle_with_another_writer_is_a_conflict_and_changes_nothing() {
    if skipped() {
        return;
    }
    let items = notes("batch_circle").await;
    // The other writer holds row 2 and is never the one PostgreSQL ends: it looks for a circle much later than the batch does.
    let mut other = items.db.pool.begin().await.unwrap();
    for sql in [
        "SET LOCAL deadlock_timeout = '60s'",
        "UPDATE batch_notes SET title = 'other' WHERE id = 2",
    ] {
        sqlx::query(sql).execute(&mut *other).await.unwrap();
    }
    let sys = Caller::system(None);
    let writes = [update(&sys, 1, "x"), update(&sys, 2, "x")];
    let batch = items.apply(&sys, &writes);
    let circle = async {
        // Asks for row 1 once the batch holds it, which is when a second look at it would have to wait.
        let held = "SELECT id FROM batch_notes WHERE id = 1 FOR UPDATE SKIP LOCKED";
        while let Some(_free) = sqlx::query(held)
            .fetch_optional(&items.db.pool)
            .await
            .unwrap()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let take = "UPDATE batch_notes SET title = 'other' WHERE id = 1";
        sqlx::query(take).execute(&mut *other).await.unwrap();
        other.commit().await.unwrap();
    };
    let both = async { tokio::join!(batch, circle) };
    let ended = tokio::time::timeout(Duration::from_secs(30), both).await;
    let after = state(&items.db).await;
    items.db.drop_schema().await;

    let refused = ended.expect("one of the two gives way").0;
    let refused = refused.map_err(|f| (f.at, f.error));
    assert!(
        matches!(&refused, Err((Some(1), ApiError::Conflict(m))) if m.contains("nothing was saved")),
        "{refused:?}"
    );
    let titles = ["other", "other", "c"].map(String::from).to_vec();
    assert_eq!(after, (titles, 0, 0));
}
