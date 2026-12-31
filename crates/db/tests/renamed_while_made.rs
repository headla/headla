//! A scheduled change that is refused because its collection or a field of it got another name after it was read still waits (issue #1856).
//!
//! The closest test is `a_change_that_runs_while_a_field_is_deleted_keeps_no_reason_that_speaks_of_it` in `deleted_field_reasons.rs`. It cannot be
//! extended: a change whose field is deleted ends, one whose field is renamed does not, and that function is at its length limit.

mod common;
#[path = "common/schema.rs"]
mod schema;

use headla_core::items::revisions::{Failure, Kept, Schedule};
use headla_core::model::rename::{apply, Change};
use headla_core::model::{Collection, Field, FieldType};
use headla_core::{ApiResult, Audit, Caller, Key};
use headla_db::{
    Db, PgRevisionRepository, PgSchemaRepository, PgSnapshotRepository, RevisionRepository,
    SchemaRepository, SnapshotRepository,
};
use serde_json::{json, Value};

const ITEM: Key = Key::Number(1);

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "collections", "articles")
}

async fn rename(db: &Db, change: Change) {
    let snaps = PgSnapshotRepository { db: db.clone() };
    let after = apply(&snaps.load().await.unwrap(), &change, None, 0);
    let model = PgSchemaRepository { db: db.clone() };
    let done = model.rename(&change, &after, None, audit("rename"));
    done.await.unwrap();
}

/// Set a change of the item with `fields`; how it is read then.
async fn set(revisions: &PgRevisionRepository, coll: &str, fields: Value) -> Schedule {
    let kept = Kept {
        fields,
        presets: vec![],
    };
    let set = revisions.add_schedule(coll, ITEM, (0, "change", &kept, None), None);
    set.await.unwrap()
}

async fn refused(revisions: &PgRevisionRepository, s: &Schedule) -> ApiResult<bool> {
    let failure = Failure {
        reason: "There is no such name.".into(),
        fields: vec![],
    };
    revisions.fail_schedule(s, &[], &failure).await
}

/// The state and the fields of the changes of the item of `coll`.
async fn states(revisions: &PgRevisionRepository, coll: &str) -> Vec<(String, Value)> {
    let all = revisions.schedules(coll, ITEM).await.unwrap();
    all.into_iter().map(|s| (s.state, s.changes)).collect()
}

/// Articles with a title and a note, and one of them.
async fn articles(db: &Db) {
    let texts = ["title", "note"].map(|name| Field::new(name, FieldType::String));
    let articles = Collection {
        fields: [Field::primary_key()].into_iter().chain(texts).collect(),
        collection: "articles".into(),
        ..Default::default()
    };
    let model = PgSchemaRepository { db: db.clone() };
    let made = model.create_collection(&articles, audit("create")).await;
    made.unwrap();
    let item = "INSERT INTO articles DEFAULT VALUES RETURNING id";
    let item: i64 = sqlx::query_scalar(item).fetch_one(&db.pool).await.unwrap();
    assert_eq!(Key::Number(item), ITEM);
}

fn title_to_headline() -> Change {
    Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: "headline".into(),
    }
}

#[tokio::test]
async fn a_change_refused_for_a_name_that_changed_meanwhile_waits_and_one_with_its_own_names_ends()
{
    let Some(db) = schema::schema("renamed_while_made").await else {
        return;
    };
    articles(&db).await;
    let revisions = PgRevisionRepository { db: db.clone() };
    let titled = set(&revisions, "articles", json!({"title": "x", "note": "y"})).await;
    let noted = set(&revisions, "articles", json!({"note": "y"})).await;
    rename(&db, title_to_headline()).await;
    let after_field = [
        refused(&revisions, &titled).await,
        refused(&revisions, &noted).await,
    ];
    let waits = states(&revisions, "articles").await;
    let next = revisions.next_due(&[]).await.unwrap().expect("it waits");
    let collection = Change::Collection {
        old: "articles".into(),
        new: "posts".into(),
    };
    rename(&db, collection).await;
    let after_collection = refused(&revisions, &next).await;
    let last = revisions.next_due(&[]).await.unwrap().expect("it waits");
    let with_its_names = refused(&revisions, &last).await;
    let ended = states(&revisions, "posts").await;
    db.drop_schema().await;
    assert_eq!(after_field, [Ok(false), Ok(true)]);
    let headline = json!({"headline": "x", "note": "y"});
    let mut waits: Vec<_> = waits.into_iter().map(|(state, _)| state).collect();
    waits.sort();
    assert_eq!(waits, ["failed", "pending"]);
    assert_eq!((&next.changes, after_collection), (&headline, Ok(false)));
    assert_eq!(
        (last.collection.as_str(), with_its_names),
        ("posts", Ok(true))
    );
    assert!(ended.contains(&("failed".into(), headline)), "{ended:?}");
}

/// The closest test is the one above. It cannot be extended: its changes set the fields themselves, and the function is at its length limit. A publish
/// sets none, and its fields are in the draft (issue #1931).
#[tokio::test]
async fn a_publish_waits_when_a_field_of_its_draft_got_another_name_and_ends_with_its_own_names() {
    let Some(db) = schema::schema("renamed_draft").await else {
        return;
    };
    articles(&db).await;
    let revisions = PgRevisionRepository { db: db.clone() };
    let save = async |fields: Value| {
        let kept = Kept {
            fields,
            presets: vec![],
        };
        let draft = revisions.put_draft("articles", ITEM, &kept, None).await;
        draft.unwrap().version
    };
    let publish = async |version: i64| {
        let none = Kept {
            fields: json!({}),
            presets: vec![],
        };
        let set =
            revisions.add_schedule("articles", ITEM, (0, "publish", &none, Some(version)), None);
        set.await.unwrap()
    };
    let fails = async |s: &Schedule, drafted: &[&str]| {
        let drafted: Vec<String> = drafted.iter().map(|f| f.to_string()).collect();
        let failure = Failure {
            reason: "There is no such name.".into(),
            fields: vec![],
        };
        revisions.fail_schedule(s, &drafted, &failure).await
    };
    let first = save(json!({"title": "x", "note": "y"})).await;
    let renamed = publish(first).await;
    rename(&db, title_to_headline()).await;
    let old_name = fails(&renamed, &["title", "note"]).await;
    let new_name = fails(&renamed, &["headline", "note"]).await;
    // The draft is saved again after the publish of `first` was set: that publish is refused for it, whatever its fields are called.
    let of_old_draft = publish(first).await;
    save(json!({"note": "z"})).await;
    let saved_again = fails(&of_old_draft, &["title"]).await;
    let of_no_draft = publish(first).await;
    revisions.drop_draft("articles", ITEM).await.unwrap();
    let thrown_away = fails(&of_no_draft, &["title"]).await;
    db.drop_schema().await;
    assert_eq!((old_name, new_name), (Ok(false), Ok(true)));
    assert_eq!((saved_again, thrown_away), (Ok(true), Ok(true)));
}
