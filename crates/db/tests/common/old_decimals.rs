//! A project with collections made before decimals were exact (issue #266), whose decimal columns are `double precision`: included by
//! `#[path]` from `decimal_columns.rs` (what the conversion at a start changes) and `decimal_locks.rs` (what it locks meanwhile).

use crate::common::config;
use headla_core::model::index::index_name;
use headla_core::{Audit, Caller, Collection, Field, FieldType, Index};
use headla_db::{Db, PgSchemaRepository, SchemaRepository};
use sqlx::AssertSqlSafe;

pub async fn run(db: &Db, sql: &str) {
    let done = sqlx::query(AssertSqlSafe(sql.to_string()))
        .execute(&db.pool)
        .await;
    assert!(done.is_ok(), "{sql}: {done:?}");
}

pub async fn texts(db: &Db, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(&db.pool).await.unwrap()
}

/// Start the project in `schema` (again).
pub async fn start(schema: &str) -> Db {
    let (db, _, guard) = Db::connect(&config(schema))
        .await
        .expect("the project starts");
    guard.release().await;
    db
}

async fn create(db: &Db, c: Collection) {
    let repo = PgSchemaRepository { db: db.clone() };
    let audit = Audit::new(
        &Caller::system(None),
        "create",
        "collections",
        &c.collection,
    );
    repo.create_collection(&c, audit).await.unwrap();
}

/// The collection `name` with an indexed `price`, a unique `cost` and an index on both, whose decimal columns are `double precision`, as
/// they were made before decimals were exact.
pub async fn old_collection(db: &Db, name: &str) {
    let mut price = Field::new("price", FieldType::Float);
    price.index = true;
    let mut cost = Field::new("cost", FieldType::Float);
    cost.unique = true;
    let both = vec!["price".to_string(), "cost".into()];
    let c = Collection {
        collection: name.into(),
        fields: vec![Field::primary_key(), price, cost],
        indexes: vec![Index {
            name: index_name(name, &both),
            fields: both,
            unique: false,
        }],
        ..Default::default()
    };
    create(db, c).await;
    run(db, &format!("ALTER TABLE {name} ALTER price TYPE double precision, ALTER cost TYPE double precision")).await;
}

/// The public may read the items of `coll`, those `rule` lets through when there is one.
pub async fn public_reads(db: &Db, coll: &str, rule: Option<&str>) {
    grant_public(db, coll, rule).await;
    assert_eq!(db.sync_policies().await.unwrap(), Vec::<String>::new());
}

/// The grant of `public_reads` as it is stored, before the policies of the tables are made from it.
pub async fn grant_public(db: &Db, coll: &str, rule: Option<&str>) {
    let anon = headla_core::ANON_ROLE;
    run(db, &format!("INSERT INTO headla_grants (role_id, collection, privilege) VALUES ('{anon}', '{coll}', 'select')")).await;
    if let Some(rule) = rule {
        run(db, &format!("INSERT INTO headla_row_policies (role_id, collection, privilege, name, using_expr) VALUES ('{anon}', '{coll}', 'select', 'dear', '{rule}')")).await;
    }
}

/// The items whose price is above 10.
pub const DEAR: Option<&str> = Some(r#"{"price": {"_gt": 10}}"#);

/// The collection `name` without a decimal field; its `thing` is an item of `shop`.
pub async fn collection_beside(db: &Db, name: &str) {
    let mut thing = Field::new("thing", FieldType::M2o);
    thing.related_collection = Some("shop".into());
    let c = Collection {
        collection: name.into(),
        fields: vec![Field::primary_key(), thing],
        ..Default::default()
    };
    create(db, c).await;
}

/// `<table>.<column> <type>` of every decimal column of the collections.
pub async fn column_types(db: &Db) -> Vec<String> {
    texts(
        db,
        "SELECT table_name || '.' || column_name || ' ' || data_type FROM information_schema.columns
         WHERE table_schema = current_schema() AND column_name IN ('price', 'cost', 'ratio') ORDER BY 1",
    )
    .await
}

/// The prices the public reads, as text: row-level security decides.
pub async fn public_prices(db: &Db) -> Vec<String> {
    public_texts(db, "SELECT price::text FROM shop ORDER BY id").await
}

pub async fn public_texts(db: &Db, sql: &'static str) -> Vec<String> {
    let mut tx = db.request_tx(&Caller::anon()).await.unwrap();
    sqlx::query_scalar(sql).fetch_all(&mut *tx).await.unwrap()
}
