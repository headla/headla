//! A deleted field takes the reasons of failed scheduled changes that speak of it with it, and so does a field that goes because it read the
//! deleted one (issue #1641).
//!
//! The closest test is `a_deleted_collection_takes_its_grants_and_the_names_of_the_fields_that_read_it` in `deleted_collection_grants.rs`. It
//! cannot be extended: it deletes the collection whose schedules this test reads, and it is near the length limit of a function.

#[path = "common/comments.rs"]
mod comments;
mod common;
#[path = "common/schema.rs"]
mod schema;
#[path = "common/waiting.rs"]
mod waiting;

use comments::add_comments;
use headla_core::items::revisions::{Failure, Kept, Schedule, SCHEDULE_OVER, UNTOLD_REASON};
use headla_core::{ApiError, ApiResult, Audit, Caller, Collection, Field, FieldType, Key};
use headla_db::{
    commit, Db, PgRevisionRepository, PgSchemaRepository, RevisionRepository, SchemaRepository,
};
use serde_json::json;
use std::time::Duration;
use waiting::until_waiting;

const ITEM: Key = Key::Number(1);

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "collections", "articles")
}

/// Articles with a title and a note, and their comments, which have a title too; one item of each.
async fn articles_and_comments(model: &PgSchemaRepository) {
    let text = |name: &str| Field::new(name, FieldType::String);
    let articles = Collection {
        collection: "articles".into(),
        fields: vec![Field::primary_key(), text("title"), text("note")],
        ..Default::default()
    };
    let made = model.create_collection(&articles, audit("create")).await;
    made.expect("the articles");
    add_comments(model).await;
    let title = text("title");
    let added = model.add_field("comments", &title, None, 9, audit("create"));
    added.await.expect("the title of the comments");
    let items =
        "INSERT INTO articles (title) VALUES ('one'); INSERT INTO comments (title) VALUES ('one')";
    let made = sqlx::raw_sql(items).execute(&model.db.pool).await;
    made.expect("the items");
}

/// A failure for a reason about `fields`.
fn about(fields: &[&str]) -> Failure {
    Failure {
        reason: format!("About {}.", fields.join(" and ")),
        fields: fields.iter().map(|f| f.to_string()).collect(),
    }
}

/// A change of an item of `coll` that failed for a reason about `fields`.
async fn failed(revisions: &PgRevisionRepository, coll: &str, fields: &[&str]) {
    let kept = Kept {
        fields: json!({"title": "x"}),
        presets: vec![],
    };
    let set = revisions.add_schedule(coll, ITEM, (4_000_000_000, "change", &kept, None), None);
    let set = set.await.expect("the change");
    let ended = revisions.fail_schedule(&set, &[], &about(fields)).await;
    assert_eq!(ended, Ok(true), "the end of the change");
}

/// Changes of an item of the articles that are due, `n` of them, as they are read when they are made.
async fn running(revisions: &PgRevisionRepository, n: usize) -> Vec<Schedule> {
    let kept = Kept {
        fields: json!({}),
        presets: vec![],
    };
    for _ in 0..n {
        let set = revisions.add_schedule("articles", ITEM, (0, "change", &kept, None), None);
        set.await.expect("the change");
    }
    // They are of one item, so `next_due` would give the first only until it ends (issue #1856).
    let due = revisions.schedules("articles", ITEM).await;
    let due = due.expect("the due changes");
    assert_eq!(due.len(), n);
    due
}

/// The change `s` is made: its schedule ends with the change of the item.
async fn made(db: &Db, s: &Schedule) -> ApiResult<()> {
    let mut audit = Audit::new(&Caller::system(None), "update", "articles", "1");
    audit.attach.schedule = Some(s.id);
    commit(db.begin().await?, &audit).await
}

/// How the changes of the item of `coll` ended, as `state: reason [fields]`.
async fn ended(db: &Db, coll: &str) -> Vec<String> {
    let revisions = PgRevisionRepository { db: db.clone() };
    let all = revisions.schedules(coll, ITEM).await.expect("the changes");
    let shown = all.into_iter().map(|s| {
        let (reason, fields) = (s.error.unwrap_or_default(), s.error_fields.join(", "));
        format!("{}: {reason} [{fields}]", s.state)
    });
    shown.collect()
}

#[tokio::test]
async fn a_deleted_field_takes_the_reasons_that_speak_of_it_with_it() {
    let Some(db) = schema::schema("deleted_field_reasons").await else {
        return;
    };
    let model = PgSchemaRepository { db: db.clone() };
    let revisions = PgRevisionRepository { db: db.clone() };
    articles_and_comments(&model).await;
    for fields in [&["title", "note"][..], &["note"], &["replies"]] {
        failed(&revisions, "articles", fields).await;
    }
    failed(&revisions, "comments", &["title"]).await;
    let gone = model.delete_field("articles", "title", audit("delete"));
    gone.await.expect("the title is deleted");
    let without_title = (ended(&db, "articles").await, ended(&db, "comments").await);
    let gone = model.delete_field("comments", "article", audit("delete"));
    gone.await
        .expect("the link is deleted, and the field that shows it");
    let without_link = ended(&db, "articles").await;
    db.drop_schema().await;
    let general = format!("failed: {UNTOLD_REASON} []");
    let note = "failed: About note. [note]";
    let replies = "failed: About replies. [replies]";
    assert_eq!(without_title.0, [general.as_str(), note, replies]);
    assert_eq!(
        without_title.1,
        ["failed: About title. [title]"],
        "a field of another collection with the same key"
    );
    assert_eq!(without_link, [general.as_str(), note, general.as_str()]);
}

// The closest test is the one above, whose changes have ended when the field goes. It cannot be extended: here they run while it goes, and
// the function is near its length limit.
#[tokio::test]
async fn a_change_that_runs_while_a_field_is_deleted_keeps_no_reason_that_speaks_of_it() {
    let Some(db) = schema::schema("deleted_field_running").await else {
        return;
    };
    let model = PgSchemaRepository { db: db.clone() };
    let revisions = PgRevisionRepository { db: db.clone() };
    articles_and_comments(&model).await;
    let due = running(&revisions, 5).await;
    let other = PgRevisionRepository {
        db: common::another_process(&db).await,
    };
    let title = about(&["title", "note"]);
    // The first ends in another process while the deletion is under way, and one that is done waits for nobody.
    let mut gate = db.begin().await.expect("a transaction");
    let turn = "SELECT pg_advisory_xact_lock(hashtext('headla_policies:' || current_schema()))";
    sqlx::query(turn).execute(&mut *gate).await.unwrap();
    let ends = async {
        until_waiting(&mut gate, 1, || false).await;
        let open = async {
            until_waiting(&mut gate, 2, || false).await;
            let done = made(&db, &due[1]);
            let done = tokio::time::timeout(Duration::from_secs(10), done).await;
            gate.commit().await.expect("the turn is free");
            done.expect("a change that is done waits for nobody")
        };
        tokio::join!(other.fail_schedule(&due[0], &[], &title), open)
    };
    let gone = model.delete_field("articles", "title", audit("delete"));
    let (gone, ended_both) = tokio::join!(gone, ends);
    other.db.pool.close().await;
    // The next ones end after it, the last two when a new field has the key.
    let after = revisions.fail_schedule(&due[2], &[], &title).await;
    let again = Field::new("title", FieldType::String);
    let made = model.add_field("articles", &again, None, 9, audit("create"));
    made.await.expect("a new title");
    let new = revisions.fail_schedule(&due[3], &[], &title).await;
    // The rights were read after the deletion, so the reason has the name of the field and its list of fields has not.
    let unlisted = Failure {
        fields: vec![],
        ..about(&["title"])
    };
    let other = revisions.fail_schedule(&due[4], &[], &unlisted).await;
    let ended = ended(&db, "articles").await;
    db.drop_schema().await;
    assert_eq!((gone, ended_both), (Ok(()), (Ok(true), Ok(()))));
    assert_eq!((after, new, other), (Ok(true), Ok(true), Ok(true)));
    let general = format!("failed: {UNTOLD_REASON} []");
    let general = general.as_str();
    assert_eq!(ended, [general, "done:  []", general, general, general]);
}

// The closest test is the one above, whose fields go while the changes are made. It cannot be extended: here a field goes before they are read, and
// the function is at its length limit (issue #1856).
#[tokio::test]
async fn a_field_deleted_before_a_change_is_read_leaves_its_reason_and_none_comes_to_a_cancelled_one(
) {
    let Some(db) = schema::schema("deleted_field_waiting").await else {
        return;
    };
    let model = PgSchemaRepository { db: db.clone() };
    let revisions = PgRevisionRepository { db: db.clone() };
    articles_and_comments(&model).await;
    let set = running(&revisions, 2).await;
    let gone = model.delete_field("articles", "note", audit("delete"));
    gone.await.expect("the note is deleted");
    let cancelled = revisions.cancel_schedule("articles", ITEM, set[0].id);
    let cancelled = cancelled.await;
    let due = revisions.next_due(&[]).await.unwrap().expect("one waits");
    let failed = revisions.fail_schedule(&due, &[], &about(&["title"])).await;
    let again = revisions.fail_schedule(&due, &[], &about(&["body"])).await;
    let over = [made(&db, &due).await, made(&db, &set[0]).await];
    let told = ended(&db, "articles").await;
    // A new note goes too: the cancelled change has forgotten the first one.
    let note = Field::new("note", FieldType::String);
    let new = model.add_field("articles", &note, None, 9, audit("create"));
    new.await.expect("a new note");
    let gone = model.delete_field("articles", "note", audit("delete"));
    gone.await.expect("the new note is deleted");
    let after = ended(&db, "articles").await;
    db.drop_schema().await;
    assert_eq!((cancelled, failed), (Ok(true), Ok(true)));
    assert_eq!(again, Ok(false), "a change ends once");
    let refused = Err(ApiError::conflict(SCHEDULE_OVER));
    assert_eq!(over, [refused.clone(), refused]);
    let mut kept = told.clone();
    kept.sort();
    assert_eq!(kept, ["cancelled:  []", "failed: About title. [title]"]);
    assert_eq!(after, told);
}
