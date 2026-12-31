//! One change of every generated policy at a time (issue #501): a second one waits until the transaction of the first ends.
//!
//! The closest tests are those of `crates/services/tests/rls/rebuilds.rs`, which show it on whole changes of the permissions. They cannot
//! be extended for this crate, whose own tests have to fail when the lock is lost.

mod common;
#[path = "common/turn.rs"]
mod turn;
#[path = "common/waiting.rs"]
mod waiting;

use common::config;
use headla_core::model::recipes::{Plan, Step};
use headla_core::model::rename::{apply, Change};
use headla_core::model::{Field, FieldType, Index};
use headla_core::Snapshot;
use headla_db::{
    in_request, rls::drop_policies, Db, PgSchemaRepository, SchemaRepository, POOL_SIZE,
};
use sqlx::{Connection, PgConnection};
use std::time::Duration;
use turn::{audit, collection, turn, waited, Changed};
use waiting::until_waiting;

/// A project of its own with no collection.
async fn project(name: &str) -> Db {
    let schema = format!("headla_it_{name}_{}", std::process::id());
    let connected = Db::connect(&config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    db
}

#[tokio::test]
async fn a_second_change_of_the_policies_waits_for_the_first() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("rebuilds").await;
    let mut first = db.begin().await.unwrap();
    drop_policies(&mut first).await.unwrap();
    // The project has no collection, so nothing but the turn itself can keep the second one waiting.
    let mut second = db.begin().await.unwrap();
    let patience = sqlx::raw_sql("SET LOCAL lock_timeout = '300ms'");
    patience.execute(&mut *second).await.unwrap();
    let during = drop_policies(&mut second).await;
    second.rollback().await.unwrap();
    first.commit().await.unwrap();
    let mut third = db.begin().await.unwrap();
    let after = drop_policies(&mut third).await;
    third.rollback().await.unwrap();
    db.drop_schema().await;
    assert!(during.is_err(), "the second one did not wait");
    assert_eq!(after, Ok(()));
}

/// Whether another process could change the policies of `schema` right now. The runtime of the test stands still meanwhile, as it does in
/// a caller that starts a server and waits for it: nothing that a rebuild left for later can run (issue #1620).
fn is_free(schema: &str) -> bool {
    let config = config(schema);
    let asked = std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let mut other = PgConnection::connect(&config.database_url).await.unwrap();
            let schema = config.pg_schema.unwrap();
            sqlx::query_scalar(
                "SELECT pg_try_advisory_xact_lock(hashtext('headla_policies:' || $1))",
            )
            .bind(schema)
            .fetch_one(&mut other)
            .await
            .unwrap()
        })
    });
    asked.join().unwrap()
}

#[tokio::test]
async fn a_rebuild_has_given_its_turn_back_when_it_returns() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("given_back").await;
    let schema = format!("headla_it_given_back_{}", std::process::id());
    let mut held = db.begin().await.unwrap();
    drop_policies(&mut held).await.unwrap();
    let during = is_free(&schema);
    held.rollback().await.unwrap();
    db.sync_policies().await.unwrap();
    let after = is_free(&schema);
    db.drop_schema().await;
    assert!(!during, "the lock that is asked for is another one");
    assert!(after, "the rebuild still has its turn");
}

/// Issue #1680: however many changes of the permissions wait for their rebuild, one connection waits for all of them. The closest test is
/// the one above; it cannot be extended, because its rebuild runs alone and never waits.
#[tokio::test]
async fn rebuilds_that_wait_hold_one_connection_together() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("together").await;
    let mut gate = turn(&db).await;
    let mut rebuilds = tokio::task::JoinSet::new();
    for _ in 0..POOL_SIZE * 2 {
        let db = db.clone();
        rebuilds.spawn(async move { in_request(db.sync_policies()).await });
    }
    until_waiting(&mut gate, 1, || false).await;
    // Time for the others to take a connection, if they did.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let in_use = db.pool.size() as usize - db.pool.num_idle();
    gate.commit().await.unwrap();
    let done = tokio::time::timeout(Duration::from_secs(60), rebuilds.join_all()).await;
    db.drop_schema().await;
    assert_eq!(in_use, 2, "the gate and one rebuild");
    let done = done.expect("the rebuilds end");
    assert_eq!(done, vec![Ok(vec![]); POOL_SIZE as usize * 2]);
}

/// Issue #1680: the change is saved, so the policies follow it also when its client goes away while the rebuild waits. The closest test is the
/// one above, in which every caller stays.
#[tokio::test]
async fn a_rebuild_goes_on_when_its_caller_goes_away() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("gone").await;
    let repo = PgSchemaRepository { db: db.clone() };
    let articles = collection("articles");
    repo.create_collection(&articles, audit()).await.unwrap();
    // A policy that no grant asks for: a rebuild takes it away.
    let stale = "CREATE POLICY hp_stale ON articles USING (true)";
    sqlx::query(stale).execute(&db.pool).await.unwrap();
    let mut gate = turn(&db).await;
    let rebuild = {
        let db = db.clone();
        tokio::spawn(async move { in_request(db.sync_policies()).await })
    };
    until_waiting(&mut gate, 1, || false).await;
    rebuild.abort();
    assert!(rebuild.await.unwrap_err().is_cancelled());
    gate.commit().await.unwrap();
    let left = "SELECT count(*) FROM pg_policies WHERE schemaname = current_schema() AND policyname = 'hp_stale'";
    let mut stale = 1;
    for _ in 0..100 {
        stale = sqlx::query_scalar::<_, i64>(left)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        if stale == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    db.drop_schema().await;
    assert_eq!(stale, 0, "nothing rebuilt the policies");
}

fn note() -> Field {
    Field::new("note", FieldType::String)
}

fn index() -> Index {
    Index {
        name: "articles_two".into(),
        fields: vec!["title".into(), "note".into()],
        unique: false,
    }
}

/// Every change of the tables, in an order in which each finds what it needs.
#[tokio::test]
async fn a_change_of_a_table_waits_for_a_rebuild_and_holds_no_table_meanwhile() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("changes").await;
    let repo = PgSchemaRepository { db: db.clone() };
    let (articles, note, two) = (collection("articles"), note(), index());
    let unique = Field {
        unique: true,
        ..note.clone()
    };
    let plan = Plan {
        steps: vec![Step::CreateCollection(collection("pages"))],
    };
    let change = Change::Collection {
        old: "articles".into(),
        new: "posts".into(),
    };
    let after = apply(&Snapshot::default(), &change, None, 0);
    let changes: Vec<(&str, Changed<'_>)> = vec![
        ("create", repo.create_collection(&articles, audit())),
        ("update", repo.update_collection(&articles, audit())),
        (
            "add a field",
            repo.add_field("articles", &note, None, 1, audit()),
        ),
        (
            "change a field",
            repo.update_field("articles", &note, &unique, audit()),
        ),
        ("add an index", repo.add_index("articles", &two, audit())),
        (
            "drop an index",
            repo.drop_index("articles", "articles_two", audit()),
        ),
        (
            "delete a field",
            repo.delete_field("articles", "note", audit()),
        ),
        ("a plan", repo.apply_plan(&plan, audit())),
        ("rename", repo.rename(&change, &after, None, audit())),
        ("delete", repo.delete_collection("posts", audit())),
    ];
    for (name, change) in changes {
        waited(&db, name, change).await;
    }
    db.drop_schema().await;
}
