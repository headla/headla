//! What a start locks while it makes the `double precision` columns of decimal fields `numeric` (issue #266), beside another instance of the
//! project that serves requests: only the tables it changes, in the order a request takes them, and a deadlock is tried again.
// Closest tests: those of `decimal_columns.rs`, about the columns, policies and indexes after a start. These hold a start in the middle
// of a conversion, and that file would pass 300 lines with them.

mod common;
#[path = "common/lock_waits.rs"]
mod lock_waits;
#[path = "common/old_decimals.rs"]
mod old_decimals;

use headla_core::Caller;
use headla_db::{Db, Tx};
use lock_waits::{someone_waits_for, waiting_for, WAIT};
use old_decimals::*;
use std::future::Future;
use std::time::Duration;

/// Does the start that waits for `table` hold the shared lock of the `auth` functions, which every writer of policies takes
/// (`rls/auth_lock.rs`)? Without it, a start of another project that writes those functions could end in a deadlock with this one.
async fn conversion_shares_the_auth_functions(db: &Db, table: &str) -> bool {
    let held = "SELECT EXISTS (SELECT 1 FROM pg_locks a JOIN pg_locks w USING (pid) WHERE NOT w.granted AND w.relation = $1::regclass
        AND a.granted AND a.locktype = 'advisory' AND a.objid = 7212025 AND a.mode = 'ShareLock')";
    sqlx::query_scalar(held)
        .bind(table)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

// Closest test: the first one of `decimal_columns.rs`. This one needs another instance at work in the middle of a conversion, so it holds the start there.
#[tokio::test]
async fn while_a_collection_is_converted_the_others_are_read_and_a_grant_taken_away_stays_away() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_shared_{}", std::process::id());
    let db = start(&schema).await;
    old_collection(&db, "shop").await;
    old_collection(&db, "stock").await;
    collection_beside(&db, "notes").await;
    run(&db, "INSERT INTO shop (price) VALUES (20)").await;
    run(&db, "INSERT INTO stock (price) VALUES (30)").await;
    run(&db, "INSERT INTO notes (thing) VALUES (1)").await;
    public_reads(&db, "shop", DEAR).await;
    public_reads(&db, "stock", DEAR).await;
    public_reads(&db, "notes", None).await;
    // Its policy reads only the id of `shop`: a table that leads to one locked table cannot take two of them in another order.
    collection_beside(&db, "drafts").await;
    policy_reading(&db, "drafts", "shop", "headla_anon").await;
    const STOCK: &str = "SELECT price::text FROM stock";
    assert_eq!(public_texts(&db, STOCK).await, ["30"]);

    let mut held = db.begin().await.unwrap();
    sqlx::query("LOCK TABLE headla_activity IN SHARE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let other_instance = async {
        someone_waits_for(&db.pool, "headla_activity").await;
        assert!(conversion_shares_the_auth_functions(&db, "headla_activity").await);
        for sql in ["SELECT id::text FROM notes", STOCK] {
            let read = tokio::time::timeout(Duration::from_secs(20), public_texts(&db, sql)).await;
            assert_eq!(read.expect("not locked").len(), 1, "{sql}");
        }
        let drafts = tokio::time::timeout(Duration::from_secs(20), request_reading(&db, "drafts"));
        let drafts = drafts.await.expect("not locked");
        drafts.rollback().await.unwrap();
        run(&db, "DELETE FROM headla_grants WHERE collection = 'stock'").await;
        held.rollback().await.unwrap();
    };
    let (again, ()) = tokio::join!(start(&schema), other_instance);
    assert!(column_types(&again)
        .await
        .iter()
        .all(|c| c.ends_with(" numeric")));
    assert_eq!(public_prices(&again).await, ["20"]);
    assert_eq!(public_texts(&again, STOCK).await, Vec::<String>::new());
    again.pool.close().await;
    db.drop_schema().await;
}

/// The project in `schema` with an old `shop` (one item, price 20) and `orders`, whose row policy reads `shop.price` (one order of it).
async fn shop_and_orders(schema: &str) -> Db {
    let db = start(schema).await;
    old_collection(&db, "shop").await;
    collection_beside(&db, "orders").await;
    run(&db, "INSERT INTO shop (price) VALUES (20)").await;
    run(&db, "INSERT INTO orders (thing) VALUES (1)").await;
    public_reads(&db, "shop", None).await;
    public_reads(&db, "orders", DEAR_THING).await;
    db
}

/// The items whose `thing` has a price above 10.
const DEAR_THING: Option<&str> = Some(r#"{"thing": {"price": {"_gt": 10}}}"#);

/// A request of the public that has just locked `table` to read it.
async fn request_reading(db: &Db, table: &str) -> Tx {
    let mut tx = db.request_tx(&Caller::anon()).await.unwrap();
    let lock = format!("LOCK TABLE {table} IN ACCESS SHARE MODE");
    sqlx::query(sqlx::AssertSqlSafe(lock))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx
}

/// The number of items of `table` `tx` reads, or the error when a lock is not free within `wait` (a time of PostgreSQL).
async fn items_read(tx: &mut Tx, table: &str, wait: &str) -> Result<i64, sqlx::Error> {
    sqlx::query("SELECT set_config('lock_timeout', $1, true)")
        .bind(wait)
        .execute(&mut **tx)
        .await?;
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&mut **tx)
        .await
}

/// Start the project in `schema` while `other_instance` works, and check that the columns of `shop` are `numeric` then. `other_instance`
/// waits at most `waits` times in a row, each time up to `WAIT`: both sides have that long and one `WAIT` more for the conversion, so a
/// wait that is too long fails with its own message, which names the table.
async fn converted_beside(
    schema: &str,
    waits: usize,
    other_instance: impl Future<Output = ()>,
) -> Db {
    let both = async { tokio::join!(start(schema), other_instance) };
    let limit: Duration = std::iter::repeat_n(WAIT, waits + 1).sum();
    let (db, ()) = tokio::time::timeout(limit, both)
        .await
        .expect("neither side hangs");
    let types = column_types(&db).await;
    assert_eq!(types, ["shop.cost numeric", "shop.price numeric"]);
    db
}

// Closest test: the one above. There the conversion holds all its locks; here it still waits for the first one, so a request can hold a
// table whose policy reads the column, and the list of these tables can grow.
#[tokio::test]
async fn a_read_whose_policy_reads_the_column_goes_on_and_a_policy_made_meanwhile_is_kept() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_order_{}", std::process::id());
    let db = shop_and_orders(&schema).await;
    collection_beside(&db, "notes").await;
    run(&db, "INSERT INTO notes (thing) VALUES (1)").await;
    let mut read = request_reading(&db, "orders").await;
    let other_instance = async {
        someone_waits_for(&db.pool, "orders").await;
        // `shop` is free, so the read never queues behind the conversion that waits for it.
        assert_eq!(items_read(&mut read, "orders", "200ms").await.unwrap(), 1);
        // A grant with a policy on a third table that reads the column, as another instance makes them.
        grant_public(&db, "notes", DEAR_THING).await;
        run(&db, "CREATE POLICY hp_new ON notes USING (EXISTS (SELECT 1 FROM shop WHERE shop.id = notes.thing AND price > 10))").await;
        read.rollback().await.unwrap();
    };
    let again = converted_beside(&schema, 1, other_instance).await;
    for sql in ["SELECT id::text FROM orders", "SELECT id::text FROM notes"] {
        assert_eq!(public_texts(&again, sql).await, ["1"], "{sql}");
    }
    again.pool.close().await;
    db.drop_schema().await;
}

/// The policy `hp_<reads>` on `table` that reads every item of the table `reads`.
async fn policy_reading(db: &Db, table: &str, reads: &str, role: &str) {
    run(db, &format!("CREATE POLICY hp_{reads} ON {table} TO {role} USING (EXISTS (SELECT 1 FROM {reads} WHERE {reads}.id = {table}.id))")).await;
}

// Closest test: the one above, whose request holds the only table with a policy that reads the column. Here three tables have one and
// the policy of each leads to the next, so the conversion waits for one table after the other, each held by its own request. A fourth one,
// `notes`, does not read the column, but its policies read two of the tables the conversion locks.
#[tokio::test]
async fn a_table_is_locked_before_the_tables_its_policies_read() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_chain_{}", std::process::id());
    let db = shop_and_orders(&schema).await;
    for table in ["notes", "visits", "wishes"] {
        collection_beside(&db, table).await;
        run(&db, &format!("INSERT INTO {table} (thing) VALUES (1)")).await;
    }
    public_reads(&db, "visits", DEAR_THING).await;
    public_reads(&db, "wishes", DEAR_THING).await;
    // `visits` reads `orders`, and `wishes` reads `visits` through `notes`, which reads of `shop` only the id.
    for (table, reads) in [
        ("visits", "orders"),
        ("notes", "shop"),
        ("notes", "visits"),
        ("wishes", "notes"),
    ] {
        policy_reading(&db, table, reads, "headla_anon").await;
    }
    let mut requests = vec![];
    for table in ["wishes", "notes", "visits"] {
        requests.push((table, request_reading(&db, table).await));
    }
    let waits = requests.len();
    let other_instance = async {
        // Everything a request reads through its policies is free while the conversion waits for that request.
        for (table, mut request) in requests {
            someone_waits_for(&db.pool, table).await;
            for read in [table, "orders", "shop"] {
                let items = items_read(&mut request, read, "200ms").await;
                assert_eq!(items.expect("not locked"), 1, "{table} reads {read}");
            }
            request.rollback().await.unwrap();
        }
    };
    let again = converted_beside(&schema, waits, other_instance).await;
    let visits = public_texts(&again, "SELECT id::text FROM visits").await;
    assert_eq!(visits, ["1"], "its policy is made again");
    let notes = public_texts(&again, "SELECT id::text FROM notes").await;
    assert_eq!(notes, ["1"], "its policies, which no grant made, are kept");
    again.pool.close().await;
    db.drop_schema().await;
}

// Closest test: the one above, whose tables have an order its requests fit. These three read each other in a circle, so all of them reach
// the same tables and only their names decide; in that test a circle would take the order away that it checks.
#[tokio::test]
async fn tables_whose_policies_read_each_other_are_locked_by_name() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_circle_{}", std::process::id());
    let db = shop_and_orders(&schema).await;
    // Made in the opposite order of their names, so the order PostgreSQL finds them in is not the expected one.
    for table in ["wishes", "visits", "notes"] {
        collection_beside(&db, table).await;
        public_reads(&db, table, DEAR_THING).await;
    }
    for (table, reads) in [
        ("notes", "wishes"),
        ("wishes", "visits"),
        ("visits", "notes"),
    ] {
        policy_reading(&db, table, reads, "headla_authenticated").await;
    }
    let mut requests = vec![];
    for table in ["notes", "visits", "wishes"] {
        requests.push((table, request_reading(&db, table).await));
    }
    let waits = requests.len();
    let other_instance = async {
        // A request holds each table, so the conversion stops at the one it locks next.
        for (table, request) in requests {
            someone_waits_for(&db.pool, table).await;
            request.rollback().await.unwrap();
        }
    };
    let again = converted_beside(&schema, waits, other_instance).await;
    again.pool.close().await;
    db.drop_schema().await;
}

// Closest test: `a_table_is_locked_before_the_tables_its_policies_read`, where the locks never cross. Here a request takes them in the other order, so PostgreSQL ends one side.
#[tokio::test]
async fn a_conversion_that_postgresql_ends_for_a_deadlock_is_tried_again() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_again_{}", std::process::id());
    let db = shop_and_orders(&schema).await;
    // The policies of `shop` and `orders` read each other's table, so no order of the locks fits every request.
    policy_reading(&db, "shop", "orders", "headla_authenticated").await;
    let first = request_reading(&db, "orders").await;
    let mut read = request_reading(&db, "shop").await;
    // PostgreSQL ends the side that looks for a deadlock while there is one. The read looks long after its wait has ended, so that is the
    // conversion. Only a superuser may set this, not the role of the request.
    let look_late =
        "SET LOCAL ROLE NONE; SET LOCAL deadlock_timeout = '1h'; SET LOCAL ROLE headla_anon";
    sqlx::raw_sql(look_late).execute(&mut *read).await.unwrap();
    let wait = format!("{}s", 2 * WAIT.as_secs());
    let other_instance = async {
        // `first` holds `orders` until the read waits for it behind the conversion. So the conversion always closes the circle, when it goes
        // on to `shop`, and looks for a deadlock after that, however busy the server is.
        someone_waits_for(&db.pool, "orders").await;
        let behind = async {
            waiting_for(&db.pool, "orders", 2).await;
            first.rollback().await.unwrap();
        };
        let (items, ()) = tokio::join!(items_read(&mut read, "orders", &wait), behind);
        assert_eq!(items.expect("the conversion gives way"), 1);
        read.rollback().await.unwrap();
    };
    let again = converted_beside(&schema, 3, other_instance).await;
    assert_eq!(public_prices(&again).await, ["20"]);
    again.pool.close().await;
    db.drop_schema().await;
}
