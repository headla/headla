//! A draft that is saved while somebody else discards it (issue #1771), the version that every save gives it (issue #1853), and what is saved for
//! an item while somebody deletes it (issue #1882).
//!
//! The closest test is `shared_row_reads_and_changes_answer_what_they_did` in `repository_rows.rs`: its `draft_steps` save and throw away one
//! after the other, and that file is at the length limit.

mod common;
#[path = "common/schema.rs"]
mod schema;
#[path = "common/waiting.rs"]
mod waiting;

use common::config;
use headla_core::items::revisions::{Kept, DRAFT_CHANGED};
use headla_core::{
    ApiError, ApiResult, Audit, Caller, Change, Collection, ColumnValue, Field, FieldType, Key,
    KeyRef, Recalc, Write,
};
use headla_db::{
    commit, Db, ItemRepository, PgItemRepository, PgRevisionRepository, PgSchemaRepository,
    RevisionRepository, SchemaRepository,
};
use serde_json::json;
use std::time::Duration;
use waiting::until_waiting;

/// The save answers what it wrote, also when the draft is gone the moment the save is over.
#[tokio::test]
async fn a_draft_that_is_discarded_as_it_is_saved_is_still_answered() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let (db, _, guard) = Db::connect(&config(&format!("headla_it_drafts_{}", std::process::id())))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    // The discard of the other person runs at the end of the save itself, so it always falls between the save and whatever follows it.
    for sql in [
        "INSERT INTO headla_collections (collection) VALUES ('drafted')",
        "CREATE TABLE drafted AS SELECT 1::bigint AS id",
        "CREATE FUNCTION discard() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN DELETE FROM headla_drafts WHERE collection = NEW.collection AND item_key = NEW.item_key; RETURN NULL; END $$",
        "CREATE CONSTRAINT TRIGGER discard AFTER INSERT ON headla_drafts DEFERRABLE INITIALLY DEFERRED
         FOR EACH ROW EXECUTE FUNCTION discard()",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    let drafts = PgRevisionRepository { db: db.clone() };
    let kept = Kept {
        fields: json!({"title": "x", "a": 1}),
        presets: vec!["a".into()],
    };
    let saved = drafts
        .put_draft("drafted", Key::Number(1), &kept, None)
        .await;
    let left = drafts.draft("drafted", Key::Number(1)).await;
    db.drop_schema().await;

    let saved = saved.expect("the save answers its draft");
    assert_eq!((saved.data, saved.presets), (kept.fields, kept.presets));
    assert!(left.unwrap().is_none(), "the draft was discarded");
}

/// Closest test: the one above, whose trigger throws every draft away, so no draft has a second version there.
#[tokio::test]
async fn every_save_gives_a_draft_a_higher_version_and_a_change_takes_only_the_one_it_names() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_draft_versions_{}", std::process::id());
    let connected = Db::connect(&config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let made = "INSERT INTO headla_collections (collection) VALUES ('drafted');
        CREATE TABLE drafted AS SELECT n::bigint AS id FROM generate_series(1, 2) n";
    sqlx::raw_sql(made).execute(&db.pool).await.unwrap();
    let drafts = PgRevisionRepository { db: db.clone() };
    let (item, other) = (Key::Number(1), Key::Number(2));
    let kept = Kept {
        fields: json!({"title": "x"}),
        presets: vec![],
    };
    let save = async |item: Key| {
        let saved = drafts.put_draft("drafted", item, &kept, None).await;
        saved.unwrap().version
    };
    // A change of the item that makes this version of its draft live.
    let publish = async |version: i64| {
        let mut audit = Audit::new(&Caller::system(None), "update", "drafted", "1");
        audit.attach.draft = Some(version);
        commit(db.begin().await.unwrap(), &audit).await
    };
    let entries = async || -> i64 {
        let count = sqlx::query_scalar("SELECT count(*) FROM headla_activity");
        count.fetch_one(&db.pool).await.unwrap()
    };
    let (first, of_other, second) = (save(item).await, save(other).await, save(item).await);
    let refused = [publish(first).await, publish(of_other).await];
    let after_refusals = entries().await;
    let taken = publish(second).await;
    let again = publish(second).await;
    let (left, untouched) = (
        drafts.draft("drafted", item).await.unwrap(),
        drafts.draft("drafted", other).await.unwrap(),
    );
    let (entries, anew) = (entries().await, save(item).await);
    let set = (0, "publish", &kept, Some(anew));
    let set = drafts.add_schedule("drafted", item, set, None).await;
    let due = drafts.next_due(&[]).await.unwrap();
    db.drop_schema().await;

    let changed = Err(ApiError::conflict(DRAFT_CHANGED));
    assert_eq!(refused, [changed.clone(), changed.clone()]);
    assert_eq!((after_refusals, taken, again), (0, Ok(()), changed));
    assert_eq!((left, entries), (None, 1));
    assert_eq!(untouched.map(|d| d.version), Some(of_other));
    assert!(first < second && second < anew, "{first} {second} {anew}");
    let kept_for = [set, Ok(due.unwrap())].map(|s| s.unwrap().draft_version);
    assert_eq!(kept_for, [Some(anew); 2]);
}

/// The notes, a collection with the items 1 and 2.
async fn notes(db: &Db) {
    let notes = Collection {
        collection: "notes".into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    };
    let audit = Audit::new(&Caller::system(None), "create", "collections", "notes");
    let model = PgSchemaRepository { db: db.clone() };
    model.create_collection(&notes, audit).await.unwrap();
    let items = "INSERT INTO notes (title) VALUES ('one'), ('two')";
    sqlx::query(items).execute(&db.pool).await.unwrap();
}

/// Save something for the note `item`: its draft, or a change set for a time.
async fn save_for(db: &Db, item: impl Into<Key>, draft: bool) -> ApiResult<()> {
    let revisions = PgRevisionRepository { db: db.clone() };
    let (item, kept) = (
        item.into(),
        Kept {
            fields: json!({}),
            presets: vec![],
        },
    );
    if draft {
        let saved = revisions.put_draft("notes", item, &kept, None).await;
        return saved.map(|_| ());
    }
    let plan = (4_000_000_000, "change", &kept, None);
    let set = revisions.add_schedule("notes", item, plan, None).await;
    set.map(|_| ())
}

/// How many drafts and scheduled changes there are.
async fn left(db: &Db) -> i64 {
    let count =
        "SELECT (SELECT count(*) FROM headla_drafts) + (SELECT count(*) FROM headla_schedules)";
    let count = sqlx::query_scalar(count).fetch_one(&db.pool);
    count.await.unwrap()
}

/// Closest test: `a_start_makes_an_older_project_forget_items_whatever_way_they_go` in `gone_items.rs`, where everything was saved before the
/// items go. It cannot be extended: here the delete is under way when the save comes, and its collections have no triggers at first.
#[tokio::test]
async fn nothing_is_saved_for_an_item_that_is_deleted_at_that_moment() {
    let Some(db) = schema::schema("saved_as_deleted").await else {
        return;
    };
    notes(&db).await;
    let mut delete = db.begin().await.unwrap();
    let gone = sqlx::query("DELETE FROM notes WHERE id = 1").execute(&mut *delete);
    assert_eq!(gone.await.unwrap().rows_affected(), 1);
    let deleted = async {
        until_waiting(&mut delete, 2, || false).await;
        delete.commit().await.unwrap();
    };
    let (draft, change, ()) =
        tokio::join!(save_for(&db, 1, true), save_for(&db, 1, false), deleted);
    let of_other = save_for(&db, 2, true).await;
    let after = left(&db).await;
    let uuid = Key::read("0190c0de-0000-7000-8000-000000000001").unwrap();
    let wrong_kind = save_for(&db, uuid, true).await;
    // The collection goes too, between the check of the item and the save.
    sqlx::query("DROP TABLE notes")
        .execute(&db.pool)
        .await
        .unwrap();
    let without_table = save_for(&db, 2, true).await;
    db.drop_schema().await;

    let missing = Err(ApiError::not_found("Item not found."));
    assert_eq!((&draft, &change), (&missing, &missing));
    assert_eq!(
        (of_other, after),
        (Ok(()), 1),
        "only the item that is there"
    );
    assert_eq!(without_table, missing);
    let refused = ApiError::failed_validation("A value has the wrong type or format.");
    assert_eq!(
        wrong_kind,
        Err(refused),
        "any other refusal says what it is"
    );
}

/// Every save of a draft or a scheduled change stops after it has looked at the item until the lock `saves` is free.
const STOP_SAVES: &str = "
    CREATE FUNCTION stop_save() RETURNS trigger LANGUAGE plpgsql AS
      $$ BEGIN PERFORM pg_advisory_xact_lock(hashtext('saves:' || current_schema())); RETURN NEW; END $$;
    CREATE TRIGGER stop_save BEFORE INSERT ON headla_drafts FOR EACH ROW EXECUTE FUNCTION stop_save();
    CREATE TRIGGER stop_save BEFORE INSERT ON headla_schedules FOR EACH ROW EXECUTE FUNCTION stop_save()";

/// Change the note `item` in each way there is: by SQL, as an item whose formulas are worked out from the stored one, and by asking whether
/// the caller may change it, which takes the lock of a change.
async fn change_in_every_way(db: &Db, item: i64) {
    let sql = sqlx::query("UPDATE notes SET title = 'new' WHERE id = $1").bind(item);
    assert_eq!(sql.execute(&db.pool).await.unwrap().rows_affected(), 1);
    let sys = Caller::system(None);
    let worked_out = Write {
        collection: "notes".into(),
        change: Change::Update(KeyRef::Known(Key::Number(item))),
        row: vec![],
        refs: vec![],
        audit: Audit::new(&sys, "update", "notes", item.to_string()),
        recalc: Some(Recalc::new(Default::default(), |stored, _held| {
            let title = format!("{}er", stored.unwrap()["title"].as_str().unwrap());
            let title = ColumnValue::Value(json!(title).into());
            Ok(vec![(Field::new("title", FieldType::String), title)])
        })),
    };
    let items = PgItemRepository { db: db.clone() };
    let done = items.apply(&sys, &[worked_out]).await;
    assert_eq!(done.ok(), Some(vec![Key::Number(item)]));
    let title = sqlx::query_scalar("SELECT title FROM notes WHERE id = $1").bind(item);
    let title: String = title.fetch_one(&db.pool).await.unwrap();
    assert_eq!(title, "newer");
    let may = items.can_update(&sys, "notes", Key::Number(item)).await;
    assert_eq!(may, Ok(true));
}

/// Closest test: the one above, where the delete is first; here the save is.
#[tokio::test]
async fn a_delete_waits_for_a_save_and_takes_what_was_saved_and_a_change_does_not_wait() {
    let Some(db) = schema::schema("deleted_as_saved").await else {
        return;
    };
    notes(&db).await;
    sqlx::raw_sql(STOP_SAVES).execute(&db.pool).await.unwrap();
    for (item, draft) in [(1, true), (2, false)] {
        let mut gate = db.begin().await.unwrap();
        let hold = "SELECT pg_advisory_xact_lock(hashtext('saves:' || current_schema()))";
        sqlx::query(hold).execute(&mut *gate).await.unwrap();
        let meanwhile = async {
            until_waiting(&mut gate, 1, || false).await;
            let change = change_in_every_way(&db, item);
            let changed = tokio::time::timeout(Duration::from_secs(10), change).await;
            changed.expect("a change does not wait for the save");
            let delete = sqlx::query("DELETE FROM notes WHERE id = $1").bind(item);
            let open = async {
                until_waiting(&mut gate, 2, || false).await;
                gate.commit().await.unwrap();
            };
            let (deleted, ()) = tokio::join!(delete.execute(&db.pool), open);
            deleted.unwrap().rows_affected()
        };
        let (saved, reached) = tokio::join!(save_for(&db, item, draft), meanwhile);
        assert_eq!((saved, reached), (Ok(()), 1), "draft: {draft}");
        assert_eq!(left(&db).await, 0, "draft: {draft}");
    }
    db.drop_schema().await;
}
