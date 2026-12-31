//! Changes of the permissions at the same time (issue #501; the attack scan found them as answers with status 500): the database
//! policies are made again after each of them, and at the end they are those of the last change.
//!
//! The closest tests are those of `access.rs`, which change one grant after another; they cannot be extended, because one change at a
//! time never meets another rebuild, and the file is at the size limit.

use headla_core::model::rename::Change;
use headla_core::{ApiResult, Caller};
use headla_services::RenameRequest;
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};
use std::future::Future;
use std::time::Duration;
use tokio::task::JoinSet;

/// The names of the generated policies on the articles, in order.
async fn generated(env: &Env) -> Vec<String> {
    let names = "SELECT policyname::text || ' ' || coalesce(qual, '') FROM pg_policies
        WHERE schemaname = current_schema() AND tablename = 'articles' ORDER BY 1";
    let names = sqlx::query_scalar(names).fetch_all(&env.db.pool).await;
    names.unwrap()
}

#[tokio::test]
async fn rebuilds_at_the_same_time_all_succeed() {
    with_env(true, |env| async move {
        let before = generated(&env).await;
        assert!(!before.is_empty());
        for _ in 0..3 {
            let mut rebuilds = JoinSet::new();
            for _ in 0..6 {
                let db = env.db.clone();
                rebuilds.spawn(async move { db.sync_policies().await });
            }
            let done = tokio::time::timeout(Duration::from_secs(60), rebuilds.join_all());
            for one in done.await.expect("the rebuilds end") {
                assert_eq!(one, Ok(vec![]));
            }
        }
        assert_eq!(generated(&env).await, before);
    })
    .await;
}

/// Wait until a connection waits for an advisory lock that `holder` holds.
async fn someone_waits_behind(env: &Env, holder: i32) {
    let waits = "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event = 'advisory'
        AND pg_blocking_pids(pid) @> ARRAY[$1::int]";
    for _ in 0..500 {
        let waiting = sqlx::query_scalar::<_, i64>(waits).bind(holder);
        if waiting.fetch_one(&env.db.pool).await.unwrap() > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no rebuild waits for the one under way");
}

#[tokio::test]
async fn a_rebuild_that_waited_does_not_bring_back_a_right_taken_away_meanwhile() {
    with_env(true, |env| async move {
        let body = json!({"role": "author", "collection": "articles", "privilege": "select", "name": "Everything",
            "using": {"id": {"_neq": 987_654}}});
        let (roles, system) = (&env.services.roles, Caller::system(None));
        let id = roles.save_row_policy(None, &body, &system).await.unwrap();
        let open = |policies: Vec<String>| policies.iter().any(|p| p.contains("987654"));
        assert!(open(generated(&env).await));
        // Another rebuild is under way.
        let mut other = env.db.begin().await.unwrap();
        headla_db::rls::drop_policies(&mut other).await.unwrap();
        let holder = sqlx::query_scalar("SELECT pg_backend_pid()");
        let holder: i32 = holder.fetch_one(&mut *other).await.unwrap();
        let db = env.db.clone();
        let waiting = tokio::spawn(async move { db.sync_policies().await });
        someone_waits_behind(&env, holder).await;
        let delete = sqlx::query("DELETE FROM headla_row_policies WHERE id = $1").bind(id);
        delete.execute(&env.db.pool).await.unwrap();
        other.commit().await.unwrap();
        let done = tokio::time::timeout(Duration::from_secs(60), waiting).await;
        assert_eq!(done.expect("the rebuild ends").unwrap(), Ok(vec![]));
        assert!(!open(generated(&env).await), "the right came back");
    })
    .await;
}

/// A transaction that has the turn of the rebuilds and holds no table, and its connection.
async fn turn(env: &Env) -> (headla_db::Tx, i32) {
    let mut other = env.db.begin().await.unwrap();
    headla_db::rls::drop_policies(&mut other).await.unwrap();
    let holder = sqlx::query_scalar("SELECT pg_backend_pid()");
    let holder: i32 = holder.fetch_one(&mut *other).await.unwrap();
    // The rebuild gives the tables back, but not its turn: only the lock of the rebuilds is left.
    sqlx::raw_sql("ROLLBACK; BEGIN; SELECT pg_advisory_xact_lock(hashtext('headla_policies:' || current_schema()))")
        .execute(&mut *other)
        .await
        .unwrap();
    (other, holder)
}

/// Makes `change`, which has to wait for a rebuild under way and hold no lock on the articles while it does; runs `meanwhile` then.
async fn waits<T>(
    env: &Env,
    change: impl Future<Output = ApiResult<T>>,
    meanwhile: &'static str,
) -> ApiResult<T> {
    let (mut other, holder) = turn(env).await;
    let rebuild = async {
        someone_waits_behind(env, holder).await;
        let locked = "SELECT count(*) FROM pg_locks WHERE relation = 'articles'::regclass AND mode = 'AccessExclusiveLock'";
        let locked = sqlx::query_scalar::<_, i64>(locked).fetch_one(&env.db.pool);
        let locked = locked.await.unwrap();
        sqlx::raw_sql(meanwhile)
            .execute(&env.db.pool)
            .await
            .unwrap();
        // The turn ends here, also for the rebuild that a change makes after its own transaction.
        sqlx::raw_sql("COMMIT; BEGIN")
            .execute(&mut *other)
            .await
            .unwrap();
        locked
    };
    let both = async { tokio::join!(change, rebuild) };
    let done = tokio::time::timeout(Duration::from_secs(60), both).await;
    let (changed, locked) = done.expect("the change ends");
    assert_eq!(locked, 0, "the change held the table while it waited");
    changed
}

/// `articles`, or its field `status`, under another key at once.
async fn rename(env: &Env, change: Change, meanwhile: &'static str) {
    let (request, system) = (RenameRequest { alias_days: 0 }, Caller::system(None));
    let renamed = env.services.schema.rename(change, request, &system);
    let renamed = waits(env, renamed, meanwhile).await;
    assert!(renamed.is_ok(), "{renamed:?}");
}

#[tokio::test]
async fn a_rename_waits_for_a_rebuild_before_it_locks_a_table() {
    with_env(true, |env| async move {
        let change = Change::Collection {
            old: "articles".into(),
            new: "posts".into(),
        };
        rename(&env, change, "SELECT 1").await;
    })
    .await;
}

#[tokio::test]
async fn a_deleted_collection_waits_for_a_rebuild_before_it_locks_a_table() {
    with_env(true, |env| async move {
        let system = Caller::system(None);
        let deleted = env.services.schema.delete_collection("articles", &system);
        assert_eq!(waits(&env, deleted, "SELECT 1").await, Ok(()));
    })
    .await;
}

/// The rename read the permissions before it waited; what it writes has to come from those of its turn.
#[tokio::test]
async fn a_rename_that_waited_keeps_what_was_changed_meanwhile() {
    with_env(true, |env| async move {
        let (roles, system) = (&env.services.roles, Caller::system(None));
        for (name, title) in [("Taken away", "gone-7"), ("Narrowed", "wide-8")] {
            let body = json!({"role": "author", "collection": "articles", "privilege": "select", "name": name,
                "using": {"status": {"_neq": title}}});
            roles.save_row_policy(None, &body, &system).await.unwrap();
        }
        let change = Change::Field {
            collection: "articles".into(),
            old: "status".into(),
            new: "state".into(),
        };
        let meanwhile = r#"DELETE FROM headla_row_policies WHERE name = 'Taken away';
            UPDATE headla_row_policies SET using_expr = '{"status": {"_eq": "narrow-9"}}' WHERE name = 'Narrowed'"#;
        rename(&env, change, meanwhile).await;
        let made = generated(&env).await.join("\n");
        let seen = ["gone-7", "wide-8", "narrow-9"].map(|title| made.contains(title));
        assert_eq!(seen, [false, false, true], "{made}");
        let kept = "SELECT using_expr FROM headla_row_policies WHERE name = 'Narrowed'";
        let kept = sqlx::query_scalar::<_, Value>(kept).fetch_one(&env.db.pool);
        assert_eq!(kept.await.unwrap(), json!({"state": {"_eq": "narrow-9"}}));
    })
    .await;
}
