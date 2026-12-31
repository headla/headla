//! The connections and the time of visitors (issue #1861). The closest test is `only_the_transactions_of_a_request_have_the_limit` in
//! `request_time.rs`, which reads the same settings; it cannot be extended, because its limit is shorter than that of a visitor, and here the
//! pool a statement runs on counts too. Over HTTP: `crates/api/tests/visitors.rs`.

mod common;

use headla_core::ApiResult;
use headla_db::*;
use sqlx::{Executor, SqlSafeStr};
use std::time::Duration;

/// The limit of a statement and of its wait for a lock, for the running work.
async fn limits(db: &Db) -> (String, String) {
    let sql = "SELECT current_setting('statement_timeout'), current_setting('lock_timeout')";
    sqlx::query_as(sql).fetch_one(&db.pool).await.unwrap()
}

fn said(statement: &str, lock: &str) -> (String, String) {
    (statement.into(), lock.into())
}

async fn long(db: &Db) -> ApiResult<(String, String)> {
    in_long_read(async { Ok(limits(db).await) }).await
}

#[tokio::test]
async fn a_visitor_has_few_connections_and_ten_seconds_and_nobody_else_is_limited() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("visitors").await;
    let theirs = db.pool.visitors.options();
    assert_eq!(theirs.get_max_connections(), 2);
    assert_eq!(theirs.get_acquire_timeout(), Duration::from_secs(5));
    let used = || db.pool.visitors.size() > 0;
    // Headla's own work, and a signed-in caller.
    assert_eq!(limits(&db).await, said("0", "0"));
    let person = for_caller(Whose::Person, in_request(limits(&db))).await;
    assert_eq!(person, said("30s", "0"));
    caller_is(true);
    let own = std::ptr::eq(&*db.pool, &db.pool.others);
    assert!(own, "work outside a request is nobody's");
    assert!(!used());
    // A visitor, and what a request becomes when its caller is known.
    let visitor = for_caller(Whose::Visitor, in_request(limits(&db))).await;
    assert_eq!(visitor, said("10s", "0"));
    assert!(used());
    let export = for_caller(Whose::Visitor, long(&db)).await.unwrap();
    assert_eq!(export, said("10s", "10s"));
    assert_eq!(
        for_caller(Whose::Person, long(&db)).await.unwrap(),
        said("0", "30s")
    );
    let changes = for_caller(Whose::Visitor, async {
        caller_is(false);
        let known = std::ptr::eq(&*db.pool, &db.pool.others);
        caller_is(true);
        (known, std::ptr::eq(&*db.pool, &db.pool.visitors))
    });
    assert_eq!(changes.await, (true, true));
    // A statement prepared by hand takes the same way; nobody else has a connection free here.
    let mut others = vec![];
    for _ in 0..POOL_SIZE {
        others.push(db.pool.others.acquire().await.unwrap());
    }
    let prepared = for_caller(Whose::Visitor, async {
        db.pool.prepare("SELECT 1".into_sql_str()).await
    });
    assert!(prepared.await.is_ok());
    drop(others);
    assert!(db.ping().await);
    db.drop_schema().await;
    assert!(db.pool.visitors.is_closed() && db.pool.others.is_closed());
    assert!(!db.ping().await, "no connection answers any more");
}

/// Signing in has connections of its own (issue #1924). The closest test is the one above; it cannot be extended, because it is at the
/// limit of the length of a function.
#[tokio::test]
async fn a_sign_in_stays_one_on_its_own_connections_whoever_the_caller_is() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("sign_in").await;
    let door = db.pool.sign_in.options();
    let theirs = db.pool.visitors.options().get_max_connections();
    // With the visitors' they are half as many as those of everybody else.
    assert_eq!(door.get_max_connections(), 2);
    assert_eq!(theirs + 2, POOL_SIZE / 2);
    assert_eq!(door.get_acquire_timeout(), Duration::from_secs(5));
    let sign_in = for_caller(Whose::SignIn, async {
        let mut kept = vec![];
        for visitor in [true, false] {
            caller_is(visitor);
            kept.push(std::ptr::eq(&*db.pool, &db.pool.sign_in));
        }
        // A task it starts is nobody's, unless it is told to stay with its caller (issue #1978).
        let (own, same) = (db.clone(), db.clone());
        let own = tokio::spawn(async move { std::ptr::eq(&*own.pool, &own.pool.others) });
        let same = for_same_caller(async move { std::ptr::eq(&*same.pool, &same.pool.sign_in) });
        kept.extend([own.await.unwrap(), tokio::spawn(same).await.unwrap()]);
        (kept, in_request(limits(&db)).await)
    });
    assert_eq!(sign_in.await, (vec![true; 4], said("10s", "0")));
    assert_eq!(db.pool.sign_in.size(), 1);
    assert_eq!(db.pool.visitors.size(), 0);
    db.drop_schema().await;
    assert!(db.pool.sign_in.is_closed());
}

/// The operator's limit counts for a visitor when it is the shorter one; the one of an export stays.
#[tokio::test]
async fn a_shorter_limit_of_the_operator_holds_for_visitors_too() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let cfg = DbConfig {
        request_limit: Duration::from_secs(3),
        ..common::config(&common::schema_name("visitors_short"))
    };
    let connected = Db::connect(&cfg).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let visitor = for_caller(Whose::Visitor, in_request(limits(&db))).await;
    let export = for_caller(Whose::Visitor, long(&db)).await.unwrap();
    db.drop_schema().await;
    assert_eq!(visitor, said("3s", "0"));
    assert_eq!(export, said("10s", "3s"));
}
