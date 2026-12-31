//! The address list of a role in the database (issue #1272): which saves write it, and what the log keeps of it and of the base of a role
//! (issue #1387).
//!
//! The closest test is `a_role_is_saved_and_changed_through_its_repository` in `role_base.rs`, whose loop compares the words of two saves;
//! the saves here and the log would make it longer than a function may be, and that file is near its size limit.

mod common;
#[path = "common/schema.rs"]
mod schema;
#[path = "common/waiting.rs"]
mod waiting;

use headla_core::{Audit, Caller, Role, RolePatch};
use headla_db::{Db, PgRoleRepository, RoleRepository};
use serde_json::json;
use std::time::Duration;

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "roles", "shop")
}

/// A change that names no list, and a seed without one, leave the saved list, and the entry of a new list holds the list that was
/// saved before it.
#[tokio::test]
async fn an_address_list_is_saved_only_by_a_change_that_names_it() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_role_list_{}", std::process::id());
    let connected = Db::connect(&common::config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let roles = PgRoleRepository { db: db.clone() };
    let list = |entry: &str| vec![entry.to_string()];
    let mut role = Role {
        ip_allow: list("::1/128"),
        is_superuser: false,
        key: None,
        ..Role::administrator("shop")
    };
    let mut saved = vec![];
    let mut done = vec![roles.upsert(&role, audit("made")).await.map(|_| true)];
    saved.push(db.load_snapshot().await);
    let patch = |list: Option<Vec<String>>| RolePatch {
        name: Some("Customers".into()),
        ip_allow: list,
        ..Default::default()
    };
    done.push(roles.update("shop", &patch(None), audit("renamed")).await);
    saved.push(db.load_snapshot().await);
    let office = patch(Some(list("203.0.113.0/24")));
    done.push(roles.update("shop", &office, audit("listed")).await);
    saved.push(db.load_snapshot().await);
    role.ip_allow = vec![];
    done.push(roles.upsert(&role, audit("seeded")).await.map(|_| true));
    saved.push(db.load_snapshot().await);
    let cleared = patch(Some(vec![]));
    // The entry of a change of the base too (issue #1198) keeps what the service wrote into it.
    let mut entry = audit("cleared");
    entry.before = Some(json!({"based_on": null}));
    entry.after = Some(json!({"based_on": "lead"}));
    done.push(roles.update("shop", &cleared, entry).await);
    saved.push(db.load_snapshot().await);
    let sql = "SELECT concat_ws(' ', action, before->>'ip_allow', after->>'ip_allow', before::jsonb - 'ip_allow', after->>'based_on') FROM headla_activity WHERE item = 'shop' ORDER BY id";
    let log = sqlx::query_scalar::<_, String>(sql)
        .fetch_all(&db.pool)
        .await;
    db.drop_schema().await;
    assert!(done.iter().all(|d| *d == Ok(true)), "{done:?}");
    let lists = saved
        .into_iter()
        .map(|s| s.unwrap().role("shop").unwrap().ip_allow.join(","));
    let want = ["::1/128", "::1/128", "203.0.113.0/24", "203.0.113.0/24", ""];
    assert_eq!(lists.collect::<Vec<_>>(), want);
    let logged = [
        r#"made ["::1/128"]"#,
        "renamed",
        r#"listed ["::1/128"] ["203.0.113.0/24"] {}"#,
        "seeded",
        r#"cleared ["203.0.113.0/24"] [] {"based_on": null} lead"#,
    ];
    assert_eq!(log.unwrap(), logged);
}

/// The roles `a`, `b` and `c`; None when the tests that need a database are skipped.
async fn three_roles(test: &str) -> Option<(Db, PgRoleRepository)> {
    let db = schema::schema(test).await?;
    let sql = "INSERT INTO headla_roles (id, name) VALUES ('a', 'A'), ('b', 'B'), ('c', 'C')";
    let made = sqlx::query(sql).execute(&db.pool).await;
    made.expect("three roles");
    let roles = PgRoleRepository { db: db.clone() };
    Some((db, roles))
}

/// The role `shop` based on `base`.
fn shop(base: Option<&str>) -> Role {
    Role {
        id: "shop".into(),
        name: "Shoppers".into(),
        based_on: base.map(String::from),
        ..Default::default()
    }
}

/// A change of the base to `base`.
fn rebase(base: Option<&str>) -> RolePatch {
    RolePatch {
        based_on: Some(base.map(String::from)),
        ..Default::default()
    }
}

/// The entries of `shop`, oldest first: the action and the values before and after.
async fn entries(db: &Db) -> Vec<String> {
    let sql = "SELECT concat_ws(' ', action, coalesce(before::jsonb::text, '-'), coalesce(after::jsonb::text, '-'))
        FROM headla_activity WHERE item = 'shop' ORDER BY id";
    let log = sqlx::query_scalar(sql).fetch_all(&db.pool).await;
    log.expect("the activity list")
}

/// Issue #1387. The closest test is the one above, whose saves name no base; ten more saves would make it longer than a function may be.
#[tokio::test]
async fn the_entry_of_a_save_holds_the_base_before_and_after_when_it_changed() {
    let Some((db, roles)) = three_roles("role_base_log").await else {
        return;
    };
    let both = RolePatch {
        ip_allow: Some(vec!["::1/128".into()]),
        ..rebase(Some("a"))
    };
    let words = RolePatch {
        description: Some("They buy".into()),
        ..Default::default()
    };
    let mut done = vec![];
    for (action, whole) in [("made", Some("a")), ("seeded", Some("a")), ("moved", None)] {
        let saved = roles.upsert(&shop(whole), audit(action)).await;
        done.push(saved.map(|_| true));
    }
    for (action, change) in [
        ("set", &rebase(Some("b"))),
        ("changed", &rebase(Some("c"))),
        ("same", &rebase(Some("c"))),
        ("words", &words),
        ("both", &both),
        ("cleared", &rebase(None)),
        ("still none", &rebase(None)),
    ] {
        done.push(roles.update("shop", change, audit(action)).await);
    }
    let log = entries(&db).await;
    db.drop_schema().await;
    assert!(done.iter().all(|d| *d == Ok(true)), "{done:?}");
    let logged = [
        r#"made - {"based_on": "a"}"#,
        "seeded - -",
        r#"moved {"based_on": "a"} {"based_on": null}"#,
        r#"set {"based_on": null} {"based_on": "b"}"#,
        r#"changed {"based_on": "b"} {"based_on": "c"}"#,
        "same - -",
        "words - -",
        r#"both {"based_on": "c", "ip_allow": []} {"based_on": "a", "ip_allow": ["::1/128"]}"#,
        r#"cleared {"based_on": "a"} {"based_on": null}"#,
        "still none - -",
    ];
    assert_eq!(log, logged);
}

/// Issue #1387. The closest test is the one above, whose saves come one after another; here another change is open while the save begins.
#[tokio::test]
async fn a_change_beside_another_one_logs_the_base_that_one_stored() {
    let Some((db, roles)) = three_roles("role_base_beside").await else {
        return;
    };
    let made = roles.upsert(&shop(Some("a")), audit("made")).await;
    let mut gate = db.begin().await.expect("a transaction");
    let other = sqlx::query("UPDATE headla_roles SET based_on = 'b' WHERE id = 'shop'");
    other.execute(&mut *gate).await.expect("the other change");
    let beside = PgRoleRepository { db: db.clone() };
    let change = async move {
        beside
            .update("shop", &rebase(Some("c")), audit("beside"))
            .await
    };
    let change = tokio::spawn(change);
    waiting::until_waiting(&mut gate, 1, || change.is_finished()).await;
    gate.commit().await.expect("the other change is saved");
    let beside = change.await.expect("the change");
    // A role that gets `shop` as its base holds its key until it is saved: a change of `shop` does not wait for it, or two roles that get
    // each other as a base at the same moment would wait for each other.
    let mut gate = db.begin().await.expect("a transaction");
    let key = sqlx::query("SELECT id FROM headla_roles WHERE id = 'shop' FOR KEY SHARE");
    key.execute(&mut *gate).await.expect("the key is held");
    let (cleared, limit) = (rebase(None), Duration::from_secs(20));
    let free = roles.update("shop", &cleared, audit("free"));
    let free = tokio::time::timeout(limit, free).await;
    gate.rollback().await.expect("the key is free");
    let log = entries(&db).await;
    db.drop_schema().await;
    assert_eq!((made, beside), (Ok(()), Ok(true)));
    assert_eq!(free, Ok(Ok(true)), "the change waited for the key");
    let logged = [
        r#"made - {"based_on": "a"}"#,
        r#"beside {"based_on": "b"} {"based_on": "c"}"#,
        r#"free {"based_on": "c"} {"based_on": null}"#,
    ];
    assert_eq!(log, logged);
}
