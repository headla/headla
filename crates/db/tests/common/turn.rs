//! A change that has to wait for its turn among the changes of the policies (issue #501). Included by `#[path]` from
//! `policy_rebuilds.rs`, `permission_turns.rs` and `permission_writes.rs`.
#![allow(dead_code)] // Not every test program that has this module uses all of it.

use super::waiting::until_waiting;
use headla_core::model::{Collection, Field, FieldType};
use headla_core::{ApiResult, Audit, Caller, Role, RowPolicy};
use headla_db::{rls::drop_policies, Db, PgRoleRepository, RoleRepository, Tx};
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub type Changed<'a> = Pin<Box<dyn Future<Output = ApiResult<()>> + 'a>>;

pub fn audit() -> Audit {
    Audit::new(&Caller::system(None), "update", "collections", "articles")
}

pub fn collection(name: &str) -> Collection {
    Collection {
        collection: name.into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    }
}

/// The roles of `db`, with the new role `r1`.
pub async fn reviewer(db: &Db) -> PgRoleRepository {
    let roles = PgRoleRepository { db: db.clone() };
    let role = Role {
        id: "r1".into(),
        name: "Reviewer".into(),
        ..Default::default()
    };
    roles.upsert(&role, audit()).await.unwrap();
    roles
}

/// The row policy that shows the role `r1` the articles whose `rule` is true.
pub fn shows(rule: Value) -> RowPolicy {
    RowPolicy {
        id: 0,
        role_id: "r1".into(),
        collection: "articles".into(),
        privilege: "select".into(),
        name: "Shown".into(),
        using_expr: Some(rule),
        check_expr: None,
    }
}

/// A transaction that has the turn and holds no table.
pub async fn turn(db: &Db) -> Tx {
    let mut gate = db.begin().await.unwrap();
    drop_policies(&mut gate).await.unwrap();
    // The policies are gone, and so is the transaction that dropped them: only the turn is held, no table.
    sqlx::raw_sql("ROLLBACK; BEGIN; SELECT pg_advisory_xact_lock(hashtext('headla_policies:' || current_schema()))")
        .execute(&mut *gate)
        .await
        .unwrap();
    gate
}

/// Runs `change` while another transaction has the turn: whether the change waited without a lock on a table that a rebuild needs.
pub async fn waited(db: &Db, name: &str, change: Changed<'_>) {
    let mut gate = turn(db).await;
    let held = async {
        until_waiting(&mut gate, 1, || false).await;
        let locks = "SELECT count(*) FROM pg_locks l JOIN pg_class c ON c.oid = l.relation
            WHERE c.relnamespace = current_schema()::regnamespace";
        let locks: i64 = sqlx::query_scalar(locks)
            .fetch_one(&mut *gate)
            .await
            .unwrap();
        gate.commit().await.unwrap();
        locks
    };
    let (changed, locks) = tokio::join!(change, held);
    assert_eq!((changed, locks), (Ok(()), 0), "{name}");
}
