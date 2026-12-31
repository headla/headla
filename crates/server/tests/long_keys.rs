//! A key of 64 characters, allowed before issue #1857, is named in the log of each start until it is renamed (issue #1925).
//!
//! The closest test is `the_documented_pattern_of_a_key_takes_the_names_the_rule_takes` in `rename.rs`: it only compares names, and with
//! a start of the project, its log and two renames that file would pass 300 lines.

mod common;

use common::api::{as_admin, ok};
use headla_testkit::{with_env, Env};
use serde_json::json;

/// What another start of the project of `env` logs.
async fn started(env: &Env) -> String {
    let (sink, _turn) = common::capture::capture().await;
    env.start_again().await.expect("a start");
    sink.text()
}

#[tokio::test]
async fn each_start_names_the_keys_postgresql_cut_until_they_are_renamed() {
    with_env(true, |env| async move {
        let (coll, field, fits) = ("c".repeat(64), "f".repeat(64), "k".repeat(63));
        let (s, admin) = as_admin(&env).await;
        let body = json!({"collection": fits, "fields": [{"field": "title", "type": "string"}]});
        ok(&s, "POST", "/collections", &admin, body).await;
        let quiet = started(&env).await;
        assert!(!quiet.contains("rename"), "{quiet}");
        for sql in [
            format!("ALTER TABLE {fits} RENAME TO {coll}"),
            format!("ALTER TABLE {coll} RENAME COLUMN title TO {field}"),
            format!("UPDATE headla_collections SET collection = '{coll}' WHERE collection = '{fits}'"),
            format!("UPDATE headla_fields SET field = '{field}' WHERE collection = '{coll}' AND field = 'title'"),
        ] {
            let done = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&env.db.pool);
            done.await.unwrap();
        }
        let told = started(&env).await;
        let keys = format!("keys=[\"{coll}\", \"{coll}.{field}\"]");
        assert!(told.contains("WARN") && told.contains(&keys), "{told}");
        for part in ["more than 63 characters", "rename them"] {
            assert!(told.contains(part), "{part}: {told}");
        }
        // What the operator is asked to do works, also with the part that PostgreSQL kept.
        let (s, admin) = as_admin(&env).await;
        let path = format!("/fields/{coll}/{field}/rename");
        let new = json!({"to": field[..63], "alias_days": 0});
        ok(&s, "POST", &path, &admin, new).await;
        let half = started(&env).await;
        assert!(half.contains(&format!("keys=[\"{coll}\"]")), "{half}");
        let path = format!("/collections/{coll}/rename");
        let new = json!({"to": coll[..63], "alias_days": 0});
        ok(&s, "POST", &path, &admin, new).await;
        let quiet = started(&env).await;
        assert!(!quiet.contains("rename"), "{quiet}");
        let item = json!({field[..63]: "kept"});
        let path = format!("/items/{}", &coll[..63]);
        ok(&s, "POST", &path, &admin, item).await;
    })
    .await;
}
