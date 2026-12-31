//! The upgrade to ID types (issue #286) on the project of the last release: every collection of the release keeps its number keys,
//! and the revision, draft and scheduled change the release holds for article 1 are still found by their item.
//!
//! The first release already holds the ID-type columns, because its migrations were one file, edited in place until then (issue #420):
//! what this test can check is that what the release holds stays as it was and reachable after this build starts on it. The closest test is
//! `this_build_upgrades_the_project_of_the_last_release_and_loses_nothing` in `upgrade.rs`, which compares tables and answer shapes;
//! it cannot read item keys, histories or the ID type of each collection, and `upgrade.rs` is near its 300-line limit.

mod common;
#[allow(dead_code)]
#[path = "../../arch/src/compat/mod.rs"]
mod compat;
#[path = "common/release.rs"]
#[allow(dead_code)]
mod release;

use common::{access_token, send, Services};
use headla_testkit::{Env, RELEASE_SCHEMA};
use release::PASSWORD;
use serde_json::Value;
use std::sync::Arc;

fn read(name: &str) -> String {
    let path = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../../release")
        .join(name);
    std::fs::read_to_string(path).unwrap_or_default()
}

#[tokio::test]
async fn the_upgrade_keeps_number_keys_and_the_revisions_drafts_and_schedules_of_items() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let dump = read("fixture.sql");
    assert!(
        dump.contains(RELEASE_SCHEMA),
        "release/fixture.sql is missing"
    );
    let env = Env::restored(&dump).await.expect("the release upgrades");
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", PASSWORD).await;
    let get = |uri: &'static str| send(&s, "GET", uri, Some(&admin), Value::Null);

    let collections = get("/collections").await.body["data"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(collections.len() > 10, "{collections:?}");
    for c in &collections {
        assert_eq!(
            c["meta"]["id_type"], "number",
            "{} keeps number keys",
            c["collection"]
        );
    }
    let article = get("/items/articles/1").await;
    assert!(article.body["data"]["id"].is_number(), "{:?}", article.body);

    for (uri, holds) in [
        ("/items/articles/1/revisions", "Kept revision"),
        ("/items/articles/1/draft", "Kept draft"),
        ("/items/articles/1/schedules", "archived"),
    ] {
        let answer = get(uri).await;
        assert_eq!(answer.status, 200, "{uri}: {:?}", answer.body);
        assert!(
            answer.body.to_string().contains(holds),
            "{uri} lost what the release held: {:?}",
            answer.body
        );
    }
    env.close().await;
}

/// The definitions of the full-text indexes (issue #29) on `table` in the schema of the run.
async fn full_text_indexes(env: &Env, table: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = $1 AND indexname LIKE 'headla_fts_%'",
    )
    .bind(table)
    .fetch_all(&env.db.pool)
    .await
    .unwrap_or_default()
}

// Closest test: `the_upgrade_keeps_number_keys_and_the_revisions_drafts_and_schedules_of_items` above, which restores the same release;
// it is about keys and histories, and the full-text search of issue #29 is another subject (its name would no longer say what it checks).
// The release was made before full-text search, so its long text fields have no full-text index and its project has no way to make one:
// the start of this build has to add both, or a new long text field fails and an old one is searched without its index.
#[tokio::test]
async fn the_upgrade_indexes_old_long_texts_by_their_words_and_a_new_long_text_field_can_be_made() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let env = Env::restored(&read("fixture.sql"))
        .await
        .expect("the release upgrades");
    // The start begins the job that indexes them (`headla_server::start`); here it is run to its end.
    env.db.index_long_texts().await.unwrap();
    let body = full_text_indexes(&env, "articles").await;
    assert_eq!(body.len(), 1, "articles.body gets its index: {body:?}");
    assert!(
        body[0].contains(r#"to_tsvector('simple'::regconfig, "left"(body, 50000))"#),
        "{body:?}"
    );
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", PASSWORD).await;
    let field =
        serde_json::json!({"field": "summary_29", "type": "text", "meta": {"full_text": true}});
    let made = send(&s, "POST", "/fields/articles", Some(&admin), field).await;
    assert_eq!(made.status, 200, "{:?}", made.body);
    assert_eq!(full_text_indexes(&env, "articles").await.len(), 2);
    let found = send(
        &s,
        "GET",
        "/items/articles?search=the&fields=id",
        Some(&admin),
        Value::Null,
    )
    .await;
    assert_eq!(found.status, 200, "{:?}", found.body);
    env.close().await;
}

/// The roles of the release after this build upgraded it; None when integration tests are skipped.
async fn upgraded_roles() -> Option<Vec<headla_core::Role>> {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return None;
    }
    let env = Env::restored(&read("fixture.sql"))
        .await
        .expect("the release upgrades");
    let snapshot = env.db.load_snapshot().await;
    env.close().await;
    let roles = snapshot.expect("the snapshot").roles;
    assert!(roles.len() >= 5, "{roles:?}");
    Some(roles)
}

// Closest test: `the_roles_of_the_release_get_uuid_ids_and_keep_their_words_as_keys` in `upgrade.rs`, which reads the roles of the same
// release; it is about their ids, and `upgrade.rs` is at its 300-line limit, so it cannot be extended.
/// No role of the release gets a base by the upgrade (issue #1096), so nobody gains a permission.
#[tokio::test]
async fn existing_roles_have_no_base_after_the_upgrade() {
    let Some(roles) = upgraded_roles().await else {
        return;
    };
    let based: Vec<_> = roles.iter().filter(|r| r.based_on.is_some()).collect();
    assert!(based.is_empty(), "{based:?}");
}

// Closest test: `existing_roles_have_no_base_after_the_upgrade` above, which reads the same roles; it is about their base.
/// Every role of the release may use the admin after the upgrade (issue #1119), so nobody is shut out by it.
#[tokio::test]
async fn existing_roles_have_the_switch_on_after_the_upgrade() {
    let Some(roles) = upgraded_roles().await else {
        return;
    };
    assert!(roles.iter().all(|r| r.admin_access), "{roles:?}");
}
