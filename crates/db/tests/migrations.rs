//! Migrations on an empty database schema: every system table, the built-in
//! roles, the project row, and a second start that changes nothing.

mod common;

use common::config;
use headla_db::{Db, DbConfig, REQUEST_LIMIT};
use sqlx::Postgres;

async fn tables(db: &Db, schema: &str) -> i64 {
    sqlx::query_scalar::<Postgres, i64>(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = $1",
    )
    .bind(schema)
    .fetch_one(&db.pool)
    .await
    .unwrap()
}

/// How many tables of Headla the files of `migrations/` make.
fn tables_of_the_migrations() -> i64 {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
    let mut count = 0;
    for file in std::fs::read_dir(dir).unwrap().flatten() {
        let text = std::fs::read_to_string(file.path()).unwrap_or_default();
        count += text
            .lines()
            .map(|l| l.trim().to_ascii_lowercase())
            .filter(|l| {
                l.starts_with("create table headla_")
                    || l.starts_with("create table if not exists headla_")
            })
            .count() as i64;
    }
    count
}

#[tokio::test]
async fn an_empty_schema_gets_every_system_table() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_mig_{}", std::process::id());
    let (db, project, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    assert!(!project.seeded);
    assert_eq!(project.secret.len(), 64);
    // Every `CREATE TABLE headla_...` of the migrations, plus the migrations record: the number follows the migrations, so an issue that adds a
    // table does not edit a number that another issue edits (issue #295).
    let tables_made = tables_of_the_migrations() + 1;
    assert_eq!(tables(&db, &schema).await, tables_made);
    let roles: Vec<String> = sqlx::query_scalar("SELECT id FROM headla_roles ORDER BY id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    assert_eq!(
        roles,
        vec![headla_core::ANON_ROLE, headla_core::AUTHENTICATED_ROLE]
    );
    let side: String =
        sqlx::query_scalar("SELECT signin_image_side FROM headla_settings WHERE id = 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(side, "right");
    // Issue #741: a session's version has the type of the person's and no default, so an insert without one fails.
    let versions = [
        ("headla_sessions".to_string(), "integer".to_string(), None),
        (
            "headla_users".into(),
            "integer".into(),
            Some("0".to_string()),
        ),
    ];
    assert_eq!(version_columns(&db, &schema).await, versions);
    the_request_roles_can_use_the_new_schema(&db, &schema).await;
    // A second start keeps the project row and adds nothing. It also leaves the shared auth functions as they are: a
    // rewrite takes locks that cross with a policy build of another environment (deadlock, issue #658).
    let functions_before = auth_function_versions(&db).await;
    let (again, second, guard) = Db::connect(&config(&schema)).await.unwrap();
    guard.release().await;
    assert_eq!(second.secret, project.secret);
    assert_eq!(tables(&again, &schema).await, tables_made);
    assert_eq!(auth_function_versions(&db).await, functions_before);
    assert!(again.ping().await);
    again.pool.close().await;
    the_role_id_rewrite_raises_its_members(&db).await;
    a_start_keeps_one_administrator(&db, &schema).await;
    db.drop_schema().await;
}

/// The tables with a `token_version` column, with its type and default.
async fn version_columns(db: &Db, schema: &str) -> Vec<(String, String, Option<String>)> {
    let sql = "SELECT table_name::text, data_type::text, column_default::text FROM information_schema.columns
               WHERE table_schema = $1 AND column_name = 'token_version' ORDER BY table_name";
    sqlx::query_as(sql)
        .bind(schema)
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// The row version of each function of the `auth` schema: it changes when the function is rewritten.
async fn auth_function_versions(db: &Db) -> Vec<(String, String)> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT p.proname::text, p.xmin::text FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = 'auth' ORDER BY p.proname",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    let names: Vec<&str> = rows.iter().map(|(name, _)| name.as_str()).collect();
    let all = "claims day_start me read_roles role roles time_zone today uid";
    assert_eq!(names.join(" "), all);
    rows
}

/// The start grants both request roles the use of the new schema and of `auth`, and `auth.uid()` exists: only the
/// role setup of a start writes these grants for a schema that did not exist before.
async fn the_request_roles_can_use_the_new_schema(db: &Db, schema: &str) {
    for role in [
        headla_core::DB_ANON_ROLE,
        headla_core::DB_AUTHENTICATED_ROLE,
    ] {
        for s in [schema, "auth"] {
            let usage: bool = sqlx::query_scalar("SELECT has_schema_privilege($1, $2, 'USAGE')")
                .bind(role)
                .bind(s)
                .fetch_one(&db.pool)
                .await
                .unwrap();
            assert!(usage, "{role} may use the schema {s}");
        }
    }
    let uid: Option<String> = sqlx::query_scalar("SELECT auth.uid()")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(uid, None);
}

/// The superuser roles of the project, by id, with their key and their members (issue #508).
async fn superusers(db: &Db) -> Vec<(String, Option<String>, Vec<String>)> {
    sqlx::query_as(
        "SELECT r.id, r.key, array_remove(array_agg(ur.user_id ORDER BY ur.user_id), NULL)
         FROM headla_roles r LEFT JOIN headla_user_roles ur ON ur.role_id = r.id
         WHERE r.is_superuser GROUP BY r.id ORDER BY r.id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap()
}

/// `name` is an active person in a role that an earlier build's superuser switch made a superuser.
async fn old_superuser(db: &Db, role: &str, name: &str) {
    // Each statement names both values, as both are bound.
    for sql in [
        "INSERT INTO headla_roles (id, name, is_superuser) SELECT $1, $1, $2 <> ''",
        "INSERT INTO headla_users (id, email, password_hash) SELECT $2, $2 || '@example.com', $1",
        "INSERT INTO headla_user_roles (user_id, role_id) VALUES ($2, $1)",
    ] {
        sqlx::query(sql)
            .bind(role)
            .bind(name)
            .execute(&db.pool)
            .await
            .unwrap();
    }
}

/// Each start keeps the superuser flag to the built-in Administrator role without leaving the project with no
/// active administrator, which would open the first-run setup to anyone (issue #508). Extends the second start
/// above: the same schema, started again after an earlier build left it so.
async fn a_start_keeps_one_administrator(db: &Db, schema: &str) {
    // The only superuser role has no `administrator` key (the key was removed, or the role was made a superuser by
    // the old switch): it becomes the Administrator role, with its people.
    old_superuser(db, "old_root", "ada").await;
    let (_, _, guard) = Db::connect(&config(schema)).await.unwrap();
    guard.release().await;
    let administrator = Some("administrator".to_string());
    let ada = vec!["ada".to_string()];
    assert_eq!(
        superusers(db).await,
        vec![("old_root".into(), administrator.clone(), ada)]
    );
    // A second superuser role next to the Administrator role: its people join the Administrator role, and it
    // becomes a plain role.
    old_superuser(db, "second_root", "bea").await;
    let (_, _, guard) = Db::connect(&config(schema)).await.unwrap();
    guard.release().await;
    let both = vec!["ada".to_string(), "bea".to_string()];
    assert_eq!(
        superusers(db).await,
        vec![("old_root".into(), administrator, both)]
    );
    // Issue #747: Bea joined the Administrator role at the start, so her sessions end; Ada was in it already.
    assert_eq!(versions(db, &["ada", "bea"]).await, vec![0, 1]);
}

/// The token versions of the people `ids`, in that order.
async fn versions(db: &Db, ids: &[&str]) -> Vec<i64> {
    let sql = "SELECT token_version::int8 FROM headla_users u JOIN unnest($1::text[]) WITH ORDINALITY AS i(id, n)
         ON i.id = u.id ORDER BY i.n";
    sqlx::query_scalar(sql)
        .bind(ids)
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// The role-id rewrite of the migrations (issue #282), run again on people of a role whose id is still a word: each of
/// them gets a raised token version (issue #747). The block is read from the migration file, so the test runs its text.
async fn the_role_id_rewrite_raises_its_members(db: &Db) {
    let path = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../../migrations/0001_initial.sql");
    let text = std::fs::read_to_string(path).unwrap();
    let after = text
        .split("ALTER TABLE headla_roles ADD COLUMN key text UNIQUE;")
        .nth(1)
        .unwrap();
    let block = &after[after.find("DO $$").unwrap()..];
    let block = &block[..block.find("END $$;").unwrap() + "END $$;".len()];
    for sql in [
        "INSERT INTO headla_roles (id, name) VALUES ('word_role', 'Word')",
        "INSERT INTO headla_users (id, email, password_hash) VALUES ('cid', 'cid@example.com', 'x')",
        "INSERT INTO headla_user_roles (user_id, role_id) VALUES ('cid', 'word_role')",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    sqlx::raw_sql(sqlx::AssertSqlSafe(block.to_string()))
        .execute(&db.pool)
        .await
        .unwrap();
    let moved: String =
        sqlx::query_scalar("SELECT role_id FROM headla_user_roles WHERE user_id = 'cid'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_ne!(moved, "word_role", "the role id was rewritten");
    assert_eq!(versions(db, &["cid"]).await, vec![1]);
}

#[tokio::test]
async fn bad_settings_are_refused() {
    let bad_schema = Db::connect(&config("Not-Valid")).await;
    assert!(matches!(bad_schema, Err(headla_db::DbError::BadSchema(_))));
    // PostgreSQL would cut it to 63 characters without a word (issue #1925).
    let too_long = format!("headla_it_{:054}", std::process::id());
    let long_schema = Db::connect(&config(&too_long)).await;
    let why = long_schema.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("at most 63 characters"), "{why}");
    let bad_url = DbConfig {
        database_url: "not a url".into(),
        pg_schema: None,
        ca_file: None,
        request_limit: REQUEST_LIMIT,
    };
    assert!(matches!(
        Db::connect(&bad_url).await,
        Err(headla_db::DbError::BadUrl(_))
    ));
    assert_eq!(
        headla_db::redact("postgres://u:pw@h/db"),
        "postgres://u:***@h/db"
    );
}
