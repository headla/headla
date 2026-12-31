//! The changes of the permissions of one process wait for each other before they take a connection (issue #1680; OWASP ASVS 5.0.0 V15.4.4).
//!
//! The closest tests are those of `policy_rebuilds.rs`, which show the rebuild that follows a change; with these the file would be over the
//! size limit.

mod common;
#[path = "common/turn.rs"]
mod turn;
#[path = "common/waiting.rs"]
mod waiting;

use common::config;
use headla_core::model::{Field, FieldType};
use headla_core::{ApiResult, Grant, PresetSource};
use headla_db::{
    in_request, Db, DbConfig, PgRoleRepository, PgSchemaRepository, RoleRepository,
    SchemaRepository, Tx, POOL_SIZE, REQUEST_LIMIT,
};
use serde_json::json;
use std::time::Duration;
use turn::{audit, collection, reviewer, shows};
use waiting::until_waiting;

/// A project of its own with the collection `articles`, and a time limit of the test's own for the requests.
async fn project(name: &str, request_limit: Duration) -> Db {
    let schema = format!("headla_it_{name}_{}", std::process::id());
    let cfg = DbConfig {
        request_limit,
        ..config(&schema)
    };
    let (db, _, guard) = Db::connect(&cfg).await.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let repo = PgSchemaRepository { db: db.clone() };
    let articles = collection("articles");
    repo.create_collection(&articles, audit()).await.unwrap();
    db
}

/// A write of the articles that is not finished: every change of the table and every rebuild waits for it.
async fn long_write(db: &Db) -> Tx {
    let mut write = db.begin().await.unwrap();
    let in_use = sqlx::raw_sql("LOCK TABLE articles IN ROW EXCLUSIVE MODE");
    in_use.execute(&mut *write).await.unwrap();
    write
}

/// How many connections of the pool are taken.
fn taken(db: &Db) -> usize {
    db.pool.size() as usize - db.pool.num_idle()
}

/// A row policy of its own on the articles, saved with the rebuild that follows it, as the service does.
async fn allow(db: Db, number: u32) -> ApiResult<Vec<String>> {
    let roles = PgRoleRepository { db: db.clone() };
    let mut policy = shows(json!({"id": {"_neq": number}}));
    policy.name = number.to_string();
    let saved = in_request(roles.save_row_policy(None, &policy, audit()));
    saved.await?;
    in_request(db.sync_policies()).await
}

/// Issue #1680: while a rebuild waits for a table in use, the changes of the permissions behind it leave the other connections free. The
/// closest test is `rebuilds_that_wait_hold_one_connection_together` in
/// `policy_rebuilds.rs`; it cannot be extended, because its rebuilds follow no change,
/// and a change waits for its turn before it is saved.
#[tokio::test]
async fn changes_behind_a_rebuild_that_waits_for_a_table_leave_connections_free() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("behind", REQUEST_LIMIT).await;
    let roles = reviewer(&db).await;
    let grant = Grant::whole("r1", "articles", "select", "allow");
    let granted = roles.replace_grant(&grant, Some("allow"), PresetSource::Given, audit());
    granted.await.unwrap();
    let mut write = long_write(&db).await;
    let mut changes = tokio::task::JoinSet::new();
    changes.spawn(allow(db.clone(), 1000));
    until_waiting(&mut write, 1, || false).await;
    let last = 1000 + POOL_SIZE + 2;
    for number in 1001..=last {
        changes.spawn(allow(db.clone(), number));
    }
    // One of them waits for the rebuild in the database.
    until_waiting(&mut write, 2, || false).await;
    // Time for the others to take a connection, if they did.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let plain = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&db.pool);
    let plain = tokio::time::timeout(Duration::from_secs(1), plain).await;
    let held = taken(&db);
    write.rollback().await.unwrap();
    let done = tokio::time::timeout(Duration::from_secs(60), changes.join_all()).await;
    let made = "SELECT coalesce(string_agg(qual, ' '), '') FROM pg_policies WHERE schemaname = current_schema()";
    let made: String = sqlx::query_scalar(made).fetch_one(&db.pool).await.unwrap();
    db.drop_schema().await;
    assert!(matches!(plain, Ok(Ok(1))), "a plain query: {plain:?}");
    assert!(
        held <= 4,
        "{held}: the write, the rebuild, one change and the query at most"
    );
    let done = done.expect("the changes end");
    assert_eq!(done, vec![Ok(vec![]); POOL_SIZE as usize + 3]);
    let missing = (1000..=last).filter(|number| !made.contains(&number.to_string()));
    assert_eq!(missing.collect::<Vec<_>>(), Vec::<u32>::new(), "{made}");
}

/// Issue #1680: the wait for the turn ends like the wait for a lock, and a change of the data model waits as long as it takes. The closest
/// test is the one above, whose changes all get their turn.
#[tokio::test]
async fn a_change_whose_turn_does_not_come_in_time_is_a_503_and_holds_no_connection() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let limit = Duration::from_millis(700);
    let db = project("late", limit).await;
    let repo = PgSchemaRepository { db: db.clone() };
    let pages = collection("pages");
    let roles = reviewer(&db).await;
    let mut write = long_write(&db).await;
    let note = Field::new("note", FieldType::String);
    let first = in_request(repo.add_field("articles", &note, None, 1, audit()));
    let behind = async {
        // The first change has the turn, and waits for the table.
        until_waiting(&mut write, 1, || false).await;
        let policy = shows(json!({"id": {"_neq": 1}}));
        let late = in_request(roles.save_row_policy(None, &policy, audit()));
        let held = async {
            tokio::time::sleep(limit / 2).await;
            taken(&db)
        };
        let model = in_request(repo.create_collection(&pages, audit()));
        let release = async {
            let ended = tokio::join!(late, held);
            write.rollback().await.unwrap();
            ended
        };
        tokio::join!(release, model)
    };
    let (first, ((late, held), model)) = tokio::join!(first, behind);
    db.drop_schema().await;
    let late = late.map_err(|e| (e.status(), e.code()));
    assert_eq!(late, Err((503, "REQUEST_TOOK_TOO_LONG")));
    assert_eq!(held, 2, "the write and the first change");
    assert_eq!((first, model), (Ok(()), Ok(())));
}

/// The commit of every change that follows waits until the transaction that this returns has ended.
async fn slow_commits(db: &Db) -> Tx {
    let wait = "CREATE FUNCTION slow_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
            PERFORM pg_advisory_xact_lock(hashtext('slow_commit:' || current_schema())); RETURN NULL; END $$;
        CREATE CONSTRAINT TRIGGER slow_commit AFTER INSERT ON headla_activity
            DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION slow_commit()";
    sqlx::raw_sql(wait).execute(&db.pool).await.unwrap();
    let mut gate = db.begin().await.unwrap();
    let lock = "SELECT pg_advisory_xact_lock(hashtext('slow_commit:' || current_schema()))";
    sqlx::raw_sql(lock).execute(&mut *gate).await.unwrap();
    gate
}

/// Give up a change of the data model that waits for `gate`, then three more, and let one stay. How many connections were taken meanwhile.
async fn give_up(db: &Db, name: &str, mut gate: Tx) -> usize {
    let add = |number: &str| {
        let (repo, name) = (
            PgSchemaRepository { db: db.clone() },
            format!("{name}_{number}"),
        );
        tokio::spawn(async move {
            let field = Field::new(&name, FieldType::String);
            repo.add_field("articles", &field, None, 1, audit()).await
        })
    };
    let first = add("0");
    until_waiting(&mut gate, 1, || false).await;
    first.abort();
    assert!(first.await.is_err_and(|e| e.is_cancelled()));
    for number in ["1", "2", "3"] {
        let next = add(number);
        // Time to take a connection, if the turn were free.
        tokio::time::sleep(Duration::from_millis(300)).await;
        next.abort();
        assert!(next.await.is_err_and(|e| e.is_cancelled()));
    }
    let stays = add("stays");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let held = taken(db);
    gate.rollback().await.unwrap();
    let done = tokio::time::timeout(Duration::from_secs(30), stays).await;
    assert_eq!(done.expect("the turn comes").unwrap(), Ok(()), "{name}");
    held
}

/// Issue #1680: PostgreSQL goes on with the statement of a client that went away, so its change keeps the turn until that ends, wherever it
/// waits. The closest test is `changes_behind_a_rebuild_that_waits_for_a_table_leave_connections_free`, whose callers all stay.
#[tokio::test]
async fn changes_that_are_given_up_hold_one_connection_together() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = project("given_up", REQUEST_LIMIT).await;
    let held = [
        give_up(&db, "table", long_write(&db).await).await,
        give_up(&db, "lock", turn::turn(&db).await).await,
        give_up(&db, "commit", slow_commits(&db).await).await,
    ];
    let columns = "SELECT column_name::text FROM information_schema.columns
        WHERE table_schema = current_schema() AND table_name = 'articles' ORDER BY ordinal_position";
    let columns: Vec<String> = sqlx::query_scalar(columns)
        .fetch_all(&db.pool)
        .await
        .unwrap();
    db.drop_schema().await;
    assert_eq!(held, [2; 3], "the gate and the first change");
    // Only a commit that had begun is carried out.
    let saved = [
        "id",
        "title",
        "table_stays",
        "lock_stays",
        "commit_0",
        "commit_stays",
    ];
    assert_eq!(columns, saved);
}
