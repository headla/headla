//! The upgrade test (issue #241): the project of the last release (`release/fixture.sql`: the demo, and a collection for every field
//! type and every kind of relation, with items) is loaded into a schema, this build's migrations run on it, and then nothing is lost:
//! every table and column is still there with its rows, and the answers of the API still have every field they had in the last
//! release (`release/answers.json`). The full self-test runs on the same project with `HEADLA_CHECK_RESTORE` (see CONTRIBUTING.md).
//! `bless_the_release_baseline` makes both files from this build when a release is cut (`.github/scripts/release-baseline.sh`).

#[path = "common/catalog.rs"]
mod catalog;
mod common;
#[allow(dead_code)]
#[path = "../../arch/src/compat/mod.rs"]
mod compat;
#[path = "common/release.rs"]
mod release;

use catalog::{catalog, dump, Catalog};
use common::{access_token, send, Services};
use headla_testkit::{drop_schema, load_dump, Env, RELEASE_SCHEMA};
use release::{answers_if, demo_logins, record, FIXTURE_KINDS, FIXTURE_TYPES, PASSWORD};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

fn path(name: &str) -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../../release")
        .join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(path(name)).unwrap_or_default()
}

fn skip() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

/// Everything in `before` is still in `after`: the tables, their columns (same type) and at least as many rows.
fn lost(before: &Catalog, after: &Catalog) -> Vec<String> {
    let mut out = vec![];
    for (table, columns) in &before.columns {
        let Some(now) = after.columns.get(table) else {
            out.push(format!("the table {table} is gone"));
            continue;
        };
        for column in columns.iter().filter(|c| !now.contains(c)) {
            out.push(format!(
                "{table}.{} ({}) is gone or of another type",
                column.0, column.1
            ));
        }
        if after.rows.get(table) < before.rows.get(table) {
            out.push(format!("{table} has fewer rows"));
        }
    }
    out
}

#[tokio::test]
async fn this_build_upgrades_the_project_of_the_last_release_and_loses_nothing() {
    if skip() {
        return;
    }
    let dump = read("fixture.sql");
    assert!(
        dump.contains(RELEASE_SCHEMA),
        "release/fixture.sql is missing"
    );
    let before_schema = load_dump(&dump).await.expect("the release loads");
    let env = Env::restored(&dump)
        .await
        .expect("this build's migrations run on the release");
    let before = catalog(&env.db.pool, &before_schema).await;
    let after = catalog(&env.db.pool, &env.schema).await;
    drop_schema(&before_schema).await;
    let gone = lost(&before, &after);
    // Rows of the log of what happened may grow (the upgrade starts the project); the rest only adds.
    assert_eq!(gone, Vec::<String>::new());
    assert!(
        before.columns.contains_key("headla_fields") && before.rows["headla_fields"] > 20,
        "{:?}",
        before.rows
    );
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", PASSWORD).await;
    let now = record(&s, &admin)
        .await
        .expect("the answers of the upgraded project");
    let released: Value = serde_json::from_str(&read("answers.json")).unwrap_or(Value::Null);
    let broken: Vec<String> = compat::shapes::all_breaking(&released, &now)
        .into_iter()
        .map(|b| b.what)
        .collect();
    // A fixture-only run asks for no answers, so an answer that would fail cannot stop it (issue #1014).
    let unasked = answers_if(false, &s, "not a token").await;
    let asked = answers_if(true, &s, "not a token").await;
    env.close().await;
    assert_eq!(unasked, Ok(None));
    assert!(asked.is_err(), "{asked:?}");
    assert_eq!(
        broken,
        Vec::<String>::new(),
        "a field of an answer of the last release is gone or of another kind"
    );
}

/// The roles of the release move to UUIDs with their old words as keys, and every row that named a role names the new id (issue #282).
/// The closest test is the one above, which checks that nothing is lost; it cannot also check the ids, so this one reads the roles.
#[tokio::test]
async fn the_roles_of_the_release_get_uuid_ids_and_keep_their_words_as_keys() {
    if skip() {
        return;
    }
    let env = Env::restored(&read("fixture.sql"))
        .await
        .expect("the release loads");
    let schema = env.schema.clone();
    let roles: Vec<(String, Option<String>, String)> = sqlx::query_as(sqlx::AssertSqlSafe(
        format!("SELECT id, key, name FROM \"{schema}\".headla_roles ORDER BY name"),
    ))
    .fetch_all(&env.db.pool)
    .await
    .unwrap_or_default();
    let stale: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT (SELECT count(*) FROM \"{schema}\".headla_grants WHERE role_id !~ '^[0-9a-f-]{{36}}$')
         + (SELECT count(*) FROM \"{schema}\".headla_user_roles WHERE role_id !~ '^[0-9a-f-]{{36}}$')
         + (SELECT count(*) FROM \"{schema}\".headla_grants WHERE presets IS NOT NULL)"
    )))
    .fetch_one(&env.db.pool)
    .await
    .unwrap_or(-1);
    env.close().await;
    let key_of = |word: &str| {
        roles
            .iter()
            .find(|(_, key, _)| key.as_deref() == Some(word))
            .map(|(id, _, _)| id.clone())
    };
    assert_eq!(key_of("anon").as_deref(), Some(headla_core::ANON_ROLE));
    assert_eq!(
        key_of("authenticated").as_deref(),
        Some(headla_core::AUTHENTICATED_ROLE)
    );
    for word in ["administrator", "editor", "author"] {
        let id = key_of(word).unwrap_or_default();
        assert!(headla_core::is_uuid(&id), "{word} has the id {id:?}");
    }
    assert_eq!(
        stale, 0,
        "a grant or membership still names a role by its word, or a grant has presets nobody gave it (issue #1172)"
    );
    assert!(roles.iter().all(|(id, _, _)| headla_core::is_uuid(id)));
}

#[tokio::test]
async fn the_release_holds_every_field_type_and_every_kind_of_relation_and_this_build_still_knows_them(
) {
    if skip() {
        return;
    }
    let env = Env::restored(&read("fixture.sql"))
        .await
        .expect("the release loads");
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", PASSWORD).await;
    let fields = send(&s, "GET", "/fields", Some(&admin), Value::Null).await;
    env.close().await;
    let all = fields.body["data"].as_array().cloned().unwrap_or_default();
    let types: Vec<&str> = all.iter().filter_map(|f| f["type"].as_str()).collect();
    let kinds: Vec<&str> = all
        .iter()
        .flat_map(|f| f["meta"]["kind"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    for t in FIXTURE_TYPES {
        assert!(types.contains(&t), "the release holds no field of type {t}");
        let known = headla_core::model::types::FieldType::from_api(t);
        assert!(
            known.is_some(),
            "{t} is not a field type of this build: field types only grow"
        );
    }
    for k in FIXTURE_KINDS {
        assert!(
            kinds.contains(&k),
            "the release holds no relation of kind {k}"
        );
    }
}

#[test]
fn an_answer_that_lost_a_field_of_the_release_is_found_and_one_that_gained_a_field_is_not() {
    let released: Value = serde_json::from_str(&read("answers.json")).unwrap_or(Value::Null);
    let request = "GET /roles";
    let row = &released[request]["fields"]["data"]["items"]["fields"];
    let name = row
        .as_object()
        .and_then(|f| f.keys().next().cloned())
        .expect("a field of a role");
    let mut fewer = released.clone();
    fewer[request]["fields"]["data"]["items"]["fields"]
        .as_object_mut()
        .map(|f| f.remove(&name));
    let found: Vec<String> = compat::shapes::all_breaking(&released, &fewer)
        .into_iter()
        .map(|b| b.what)
        .collect();
    assert_eq!(found, vec![format!("{request}.data[].{name} was removed")]);
    let mut more = released.clone();
    more[request]["fields"]["data"]["items"]["fields"]["added_later"] =
        serde_json::json!({"types": ["string"]});
    assert!(compat::shapes::all_breaking(&released, &more).is_empty());
    assert!(compat::shapes::all_breaking(&released, &released).is_empty());
}

#[tokio::test]
async fn a_migration_that_drops_a_column_or_loses_a_row_is_found_by_the_upgrade_test() {
    if skip() {
        return;
    }
    let dump = read("fixture.sql");
    let (a, b) = (
        load_dump(&dump).await.expect("loads"),
        load_dump(&dump).await.expect("loads"),
    );
    let env = Env::restored(&dump)
        .await
        .expect("an environment to read with");
    let pool = &env.db.pool;
    let same = lost(&catalog(pool, &a).await, &catalog(pool, &b).await);
    for sql in [
        format!("ALTER TABLE \"{b}\".headla_fields DROP COLUMN help_text"),
        format!("ALTER TABLE \"{b}\".headla_roles RENAME TO headla_groups"),
        format!("DELETE FROM \"{b}\".headla_user_roles"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(pool)
            .await
            .expect("the change runs");
    }
    let found = lost(&catalog(pool, &a).await, &catalog(pool, &b).await);
    env.close().await;
    drop_schema(&a).await;
    drop_schema(&b).await;
    assert_eq!(
        same,
        Vec::<String>::new(),
        "a schema loaded twice loses nothing"
    );
    let text = found.join("; ");
    assert!(
        text.contains("headla_fields.help_text")
            && text.contains("the table headla_roles is gone")
            && text.contains("headla_user_roles has fewer rows"),
        "{text}"
    );
}

/// Make `release/answers.json` and `release/fixture.sql` from this build: run it when a release is cut, on purpose.
#[tokio::test]
#[ignore = "writes the baseline of the release; run it on purpose when a release is cut"]
async fn bless_the_release_baseline() {
    bless(true).await;
}

/// Make only `release/fixture.sql` from this build, after a change to the baseline migration (issue #972): the answers of the last
/// release stay as they are.
#[tokio::test]
#[ignore = "writes the fixture of the release; run it on purpose after changing the baseline migration"]
async fn bless_the_release_fixture() {
    bless(false).await;
}

/// Make the fixture, and the answers too when `with_answers`. The dump comes first, so reading the answers cannot change it and both
/// modes keep the same project.
async fn bless(with_answers: bool) {
    let env = Env::new(false).await.expect("an environment");
    let seeded = env.services.seed(&demo_logins(), &|| {}).await;
    assert!(seeded.expect("the demo"));
    env.services.sync_policies().await.expect("policies");
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", PASSWORD).await;
    release::make_fixture(&s, &admin).await;
    let dump = dump(&env.schema, &env.db.pool).await.expect("a dump");
    let answers = answers_if(with_answers, &s, &admin).await.expect("answers");
    if let Some(answers) = answers {
        let text = serde_json::to_string_pretty(&answers).unwrap_or_default() + "\n";
        std::fs::write(path("answers.json"), text).expect("answers.json");
    }
    env.close().await;
    std::fs::write(path("fixture.sql"), dump).expect("fixture.sql");
    let again = Env::restored(&read("fixture.sql"))
        .await
        .expect("the new fixture loads");
    let t: Services = Arc::new(again.offline_services());
    let token = access_token(&t, "admin@example.com", PASSWORD).await;
    let a = send(&t, "GET", "/collections", Some(&token), Value::Null).await;
    again.close().await;
    assert_eq!(a.status, 200);
}
