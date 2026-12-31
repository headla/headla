//! The alias a rename leaves behind stores the time the data model gives it, not a second clock in the database (issue #739),
//! and a data model without that alias is refused. The rename of a field then follows in the drafts and the scheduled changes that hold
//! it (issue #1358), and in the fields that the reason of a failed change speaks of (issue #1568).
//!
//! The closest test is `renames_keep_data_permissions_and_row_security_working` in `crates/services/tests/rename.rs`, which now
//! also reads the alias time back. It cannot be the only one: the merge gate's mutation run (#521) runs only the tests of the
//! crate it mutates, so the time written in `repositories::model::rename` needs a test in `headla-db`. The other tests of this
//! crate (`raise.rs`, `sealed.rs`) are about sessions and sealed columns, so they cannot be extended for it.

mod common;

use common::config;
use headla_core::items::revisions::{Failure, Kept};
use headla_core::model::rename::{apply, Change};
use headla_core::model::{Collection, Field, FieldType};
use headla_core::{Audit, Caller, Key};
use headla_db::{
    commit, Db, PgRevisionRepository, PgSchemaRepository, PgSnapshotRepository, RevisionRepository,
    SchemaRepository, SnapshotRepository,
};
use serde_json::{json, Value};

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "collections", "posts")
}

fn articles_to_posts() -> Change {
    Change::Collection {
        old: "articles".into(),
        new: "posts".into(),
    }
}

/// What waits for an item of `posts`, as fields and the names of those that presets filled in: its draft, then its schedules.
type Waiting = Vec<(Value, Vec<String>)>;

/// How a schedule ended: its state, the reason, and the fields the reason speaks of.
type Ended = (String, Option<String>, Vec<String>);

/// Two schedules of another item of `posts` that have run: the first failed for a reason about `title` and `note`, the second is done.
async fn two_that_ran(revisions: &PgRevisionRepository, item: Key, kept: &Kept) {
    let failure = Failure {
        reason: "No.".into(),
        fields: vec!["title".into(), "note".into()],
    };
    let mut set = vec![];
    for at in [4_000_000_000, 4_000_000_001] {
        let new = revisions.add_schedule("posts", item, (at, "change", kept, None), None);
        set.push(new.await.unwrap());
    }
    let failed = revisions.fail_schedule(&set[0], &[], &failure).await;
    assert_eq!(failed, Ok(true));
    let mut done = Audit::new(&Caller::system(None), "update", "posts", item.to_string());
    done.attach.schedule = Some(set[1].id);
    let tx = revisions.db.begin().await.unwrap();
    commit(tx, &done).await.unwrap();
}

/// A draft, a schedule that waits and one that is cancelled, all with the field `title`, after `title` is renamed to `headline`; and how the changes of
/// [`two_that_ran`] ended, as it is read then.
async fn field_rename(
    db: &Db,
    repo: &PgSchemaRepository,
    snaps: &PgSnapshotRepository,
) -> (Waiting, Vec<Ended>) {
    let items = sqlx::query("INSERT INTO posts (title) VALUES ('one'), ('two')");
    items.execute(&db.pool).await.unwrap();
    let revisions = PgRevisionRepository { db: db.clone() };
    let item = Key::Number(1);
    let kept = Kept {
        fields: json!({"title": null, "note": "x"}),
        presets: vec!["title".into()],
    };
    let draft = revisions.put_draft("posts", item, &kept, None).await;
    draft.unwrap();
    let mut ids = vec![];
    for at in [4_000_000_000, 4_000_000_001] {
        let set = revisions.add_schedule("posts", item, (at, "change", &kept, None), None);
        ids.push(set.await.unwrap().id);
    }
    let cancelled = revisions.cancel_schedule("posts", item, ids[1]).await;
    assert_eq!(cancelled, Ok(true));
    let other = Key::Number(2);
    two_that_ran(&revisions, other, &kept).await;
    let change = Change::Field {
        collection: "posts".into(),
        old: "title".into(),
        new: "headline".into(),
    };
    let after = apply(&snaps.load().await.unwrap(), &change, None, 0);
    let done = repo.rename(&change, &after, None, audit("rename"));
    done.await.unwrap();
    let draft = revisions.draft("posts", item).await.unwrap().unwrap();
    let schedules = revisions.schedules("posts", item).await.unwrap();
    let schedules = schedules.into_iter().map(|s| (s.changes, s.presets));
    let waiting = [(draft.data, draft.presets)].into_iter().chain(schedules);
    let ran = revisions.schedules("posts", other).await.unwrap();
    let ran = ran.into_iter().map(|s| (s.state, s.error, s.error_fields));
    (waiting.collect(), ran.collect())
}

#[tokio::test]
async fn the_alias_is_written_with_the_time_of_the_data_model() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_alias_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let repo = PgSchemaRepository { db: db.clone() };
    let snaps = PgSnapshotRepository { db: db.clone() };
    let articles = Collection {
        collection: "articles".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            Field::new("note", FieldType::String),
        ],
        ..Default::default()
    };
    let made = repo.create_collection(&articles, audit("create")).await;
    let before = snaps.load().await.expect("the data model");
    let change = articles_to_posts();
    let until = 4_000_000_000;
    // A data model that has no alias for the old key is refused, and nothing changes.
    let bare = apply(&before, &change, None, 1234);
    let refused = repo
        .rename(&change, &bare, Some(until), audit("rename"))
        .await;
    let after = apply(&before, &change, Some(until), 1234);
    let done = repo
        .rename(&change, &after, Some(until), audit("rename"))
        .await;
    let read = snaps.load().await.expect("the data model");
    let (waiting, ran) = field_rename(&db, &repo, &snaps).await;
    db.drop_schema().await;
    assert!(made.is_ok(), "{made:?}");
    assert!(refused.is_err(), "a data model without the alias");
    assert!(done.is_ok(), "{done:?}");
    let alias = read.aliases.iter().find(|a| a.old_key == "articles");
    assert_eq!(alias.map(|a| (a.created, a.expires)), Some((1234, until)));
    let renamed = || {
        let fields = json!({"headline": null, "note": "x"});
        (fields, vec!["headline".to_string()])
    };
    let over = json!({"title": null, "note": "x"});
    let expected = [renamed(), renamed(), (over, vec!["title".to_string()])];
    assert_eq!(
        waiting, expected,
        "the draft and the waiting change follow, a change that is over does not"
    );
    let named = vec!["headline".to_string(), "note".to_string()];
    let failed = ("failed".to_string(), Some("No.".to_string()), named);
    assert_eq!(ran, [failed, ("done".to_string(), None, vec![])]);
}
