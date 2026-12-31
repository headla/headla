//! Shared by the tests of presets (issue #1172): no request can set presets yet, so they are planted by SQL.

#![allow(dead_code)]

use headla_core::{Caller, Key, Query};
use headla_testkit::Env;
use serde_json::{json, Value};

/// Give the grant of the demo role `role` for `privilege` on `coll` these presets.
pub async fn plant(env: &Env, role: &str, (coll, privilege): (&str, &str), presets: Value) {
    let done = sqlx::query(
        "UPDATE headla_grants g SET presets = $4 FROM headla_roles r
         WHERE r.id = g.role_id AND r.key = $1 AND g.collection = $2 AND g.privilege = $3",
    )
    .bind(role)
    .bind(coll)
    .bind(privilege)
    .bind(presets)
    .execute(&env.db.pool)
    .await
    .unwrap();
    assert_eq!(done.rows_affected(), 1, "{role} {coll} {privilege}");
    env.services.ctx.written().await;
}

/// Let `role` do everything with the collections `colls`.
pub async fn allow(env: &Env, role: &str, colls: &[&str]) {
    for coll in colls {
        for privilege in headla_core::PRIVILEGES {
            limit(env, role, (coll, privilege), None).await;
        }
    }
}

/// An allow grant of `role` with the column list `columns`.
pub async fn limit(env: &Env, role: &str, on: (&str, &str), columns: Option<&[&str]>) {
    let columns = columns.map(|c| c.iter().map(|f| f.to_string()).collect());
    let sys = Caller::system(None);
    let roles = &env.services.roles;
    let set = roles.set_grant(role, on.0, on.1, Some("allow"), columns, &sys);
    set.await.unwrap();
}

/// The fields `list` of an item, read without any limit.
pub async fn read(env: &Env, coll: &str, id: Key, list: &str) -> Value {
    let q = Query::parse(&[("fields".to_string(), list.to_string())]).unwrap();
    let sys = Caller::system(None);
    env.services.items.get(coll, id, &q, &sys).await.unwrap()
}

/// The status and the title of a demo article.
pub async fn article(env: &Env, id: Key) -> (Value, Value) {
    let item = read(env, "articles", id, "status,title").await;
    (item["status"].clone(), item["title"].clone())
}

/// The status "archived", which no article of the demo gets by itself.
pub fn archived() -> Value {
    json!({"status": "archived"})
}
