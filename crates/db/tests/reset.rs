//! `reset_database` drops and recreates a database, `ensure_database` makes one that is missing and leaves one that is there; maintenance
//! databases are refused.

use headla_db::{
    ensure_database, reset_database, reset_project, Db, DbConfig, DbError, DEFAULT_DATABASE_URL,
    REQUEST_LIMIT,
};
use sqlx::{Connection, PgConnection};

fn base_url() -> String {
    std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into())
}

/// The same server with another database name.
fn with_database(url: &str, name: &str) -> String {
    let (server, _) = url.rsplit_once('/').unwrap();
    format!("{server}/{name}")
}

#[tokio::test]
async fn reset_gives_an_empty_database() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let name = format!("headla_it_reset_{}", std::process::id());
    let url = with_database(&base_url(), &name);
    assert_eq!(reset_database(&url, None).await.unwrap(), name);
    // Issue #1062: a database that is there is left as it is (the last assertions of this test find it empty only after the reset).
    assert!(!ensure_database(&url, None).await.unwrap());
    let cfg = DbConfig {
        database_url: url.clone(),
        pg_schema: None,
        ca_file: None,
        request_limit: REQUEST_LIMIT,
    };
    let (db, project, guard) = Db::connect(&cfg).await.unwrap();
    guard.release().await;
    assert!(!project.seeded);
    a_dropped_auth_function_is_back_after_the_next_start(&db, &cfg).await;
    db.pool.close().await;
    assert!(!ensure_database(&url, None).await.unwrap());
    assert!(headla_tables(&url).await > 0, "the tables are still there");
    // Issue #1863: the reset of a project empties it and keeps its id, so its files stay its own.
    let id = project_id(&url).await;
    assert_eq!(reset_project(&cfg).await.unwrap(), name);
    assert_eq!(project_id(&url).await, id);
    // A second reset empties it again, and a database without a project gets no id from the reset.
    reset_database(&url, None).await.unwrap();
    assert_eq!(reset_project(&cfg).await.unwrap(), name);
    assert_eq!(headla_tables(&url).await, 0);
    drop_database(&name).await;
}

/// The id of the project in the database at `url`.
async fn project_id(url: &str) -> String {
    let mut conn = PgConnection::connect(url).await.unwrap();
    let id = sqlx::query_scalar("SELECT project_id::text FROM headla_settings");
    let id = id.fetch_one(&mut conn).await.unwrap();
    conn.close().await.unwrap();
    id
}

/// The Headla tables of the database at `url`.
async fn headla_tables(url: &str) -> i64 {
    let mut conn = PgConnection::connect(url).await.unwrap();
    let tables = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_name LIKE 'headla_%'",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
    tables
}

async fn drop_database(name: &str) {
    let mut admin = PgConnection::connect(&with_database(&base_url(), "postgres"))
        .await
        .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE \"{name}\" WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await
    .unwrap();
}

/// Issue #1062: several runs may ask for the same missing database at once; one makes it and all of them can use it. The closest
/// test, `reset_gives_an_empty_database`, owns one database that is there from its first line, so none is missing in it.
#[tokio::test]
async fn a_missing_database_is_made_once_whoever_asks_first() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let name = format!("headla_it_ensure_{}", std::process::id());
    let url = with_database(&base_url(), &name);
    let ask = || ensure_database(&url, None);
    let (a, b, c, d) = tokio::join!(ask(), ask(), ask(), ask());
    let made = [a.unwrap(), b.unwrap(), c.unwrap(), d.unwrap()];
    assert_eq!(made.iter().filter(|m| **m).count(), 1, "{made:?}");
    assert_eq!(headla_tables(&url).await, 0);
    drop_database(&name).await;
}

/// Start the project in `cfg` again and read `auth.uid()` without claims: `None` when the function is the one Headla writes.
async fn uid_after_a_start(cfg: &DbConfig) -> Result<Option<String>, sqlx::Error> {
    let (again, _, guard) = Db::connect(cfg).await.unwrap();
    guard.release().await;
    let uid = sqlx::query_scalar("SELECT auth.uid()")
        .fetch_one(&again.pool)
        .await;
    again.pool.close().await;
    uid
}

/// Issue #728: a start repairs a shared `auth` function that was dropped by hand while the schema comment still holds the
/// current checksum. It runs here because this test owns its database: dropping the function in the shared database
/// would break the other tests that run at the same time. Issue #871 extends it with the other repairs of the start:
/// a body edited by hand, an overload left under the same name, and a revoked use of the schema.
async fn a_dropped_auth_function_is_back_after_the_next_start(db: &Db, cfg: &DbConfig) {
    sqlx::query("DROP FUNCTION auth.uid()")
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(uid_after_a_start(cfg).await.unwrap(), None);
    the_caller_without_claims_is_the_public_role(db).await;
    an_edited_auth_function_is_written_again(db, cfg).await;
    a_dropped_auth_function_is_back_beside_an_overload(db, cfg).await;
    a_revoked_use_of_the_auth_schema_is_granted_again(db, cfg).await;
    an_overload_with_a_default_is_dropped_by_the_next_start(db, cfg).await;
    a_changed_return_type_is_written_again(db, cfg).await;
    a_changed_parameter_is_written_again(db, cfg).await;
}

/// Issue #1138: `auth.me` takes a text. PostgreSQL can neither rename a parameter nor take its default away in place, so the start
/// drops such a function, and an `auth.me()` beside it, and writes its own.
async fn a_changed_parameter_is_written_again(db: &Db, cfg: &DbConfig) {
    sqlx::raw_sql(
        "DROP FUNCTION auth.me(text); \
         CREATE FUNCTION auth.me(x text DEFAULT 'email') RETURNS text LANGUAGE sql STABLE AS $f$ SELECT x $f$; \
         CREATE FUNCTION auth.me() RETURNS text LANGUAGE sql STABLE AS $f$ SELECT 'shadow' $f$",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert_eq!(uid_after_a_start(cfg).await.unwrap(), None);
    let takes: Vec<String> = sqlx::query_scalar(
        "SELECT pg_get_function_arguments(oid) FROM pg_proc WHERE pronamespace = 'auth'::regnamespace AND proname = 'me'",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(takes, ["field text"]);
}

/// Issue #767: without claims, the caller is the public role, by its real id (never the word `anon`), so a compiled
/// `'<public role id>' = ANY (auth.read_roles())` policy matches.
async fn the_caller_without_claims_is_the_public_role(db: &Db) {
    for f in ["roles", "read_roles"] {
        let sql = format!("SELECT auth.{f}()");
        let roles: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            roles,
            vec![headla_core::ANON_ROLE.to_string()],
            "auth.{f}()"
        );
    }
}

/// The `auth` routines under the names a start writes: one per name once the start has repaired the schema.
async fn auth_routines(db: &Db) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_proc WHERE pronamespace = 'auth'::regnamespace
         AND proname::text = ANY(ARRAY['claims', 'uid', 'role', 'roles', 'read_roles', 'me'])",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap()
}

/// Issue #871 (second review): an overload with a default argument makes every `auth.uid()` call ambiguous ("function
/// auth.uid() is not unique"). It changes the stored checksum, so the next start drops it; an overload without a default
/// is dropped too, so one routine per name is left.
async fn an_overload_with_a_default_is_dropped_by_the_next_start(db: &Db, cfg: &DbConfig) {
    sqlx::raw_sql(
        "CREATE FUNCTION auth.uid(x int DEFAULT NULL) RETURNS text LANGUAGE sql STABLE AS $f$ SELECT 'shadow' $f$; \
         CREATE FUNCTION auth.role(x int) RETURNS text LANGUAGE sql STABLE AS $f$ SELECT 'other' $f$",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let uid = uid_after_a_start(cfg).await;
    assert!(
        matches!(uid, Ok(None)),
        "auth.uid() after the start: {uid:?}"
    );
    assert_eq!(auth_routines(db).await, 6);
}

/// Issue #871 (second review): `auth.uid()` recreated with another return type cannot be replaced in place ("cannot
/// change return type of existing function"), so the start drops it first and the project still starts.
async fn a_changed_return_type_is_written_again(db: &Db, cfg: &DbConfig) {
    sqlx::raw_sql(
        "DROP FUNCTION auth.uid(); \
         CREATE FUNCTION auth.uid() RETURNS uuid LANGUAGE sql STABLE AS $f$ SELECT gen_random_uuid() $f$",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert_eq!(uid_after_a_start(cfg).await.unwrap(), None);
    let returns: String = sqlx::query_scalar("SELECT pg_typeof(auth.uid())::text")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(returns, "text");
    assert_eq!(auth_routines(db).await, 6);
}

/// Issue #871: a body edited by hand, with the schema comment unchanged, is written again by the next start.
async fn an_edited_auth_function_is_written_again(db: &Db, cfg: &DbConfig) {
    sqlx::raw_sql(
        "CREATE OR REPLACE FUNCTION auth.uid() RETURNS text LANGUAGE sql STABLE AS $f$ SELECT 'edited' $f$",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert_eq!(uid_after_a_start(cfg).await.unwrap(), None);
}

/// Issue #871: `auth.uid()` dropped while an `auth.uid(text)` exists still counts as missing, so the start writes it again.
async fn a_dropped_auth_function_is_back_beside_an_overload(db: &Db, cfg: &DbConfig) {
    sqlx::raw_sql(
        "DROP FUNCTION auth.uid(); \
         CREATE FUNCTION auth.uid(x text) RETURNS text LANGUAGE sql STABLE AS $f$ SELECT x $f$",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let uid = uid_after_a_start(cfg).await;
    assert!(
        matches!(uid, Ok(None)),
        "auth.uid() after the start: {uid:?}"
    );
}

/// Issue #871: a revoked `USAGE ON SCHEMA auth` is granted again by the next start (Design point 3 of #728).
async fn a_revoked_use_of_the_auth_schema_is_granted_again(db: &Db, cfg: &DbConfig) {
    sqlx::raw_sql("REVOKE USAGE ON SCHEMA auth FROM headla_anon")
        .execute(&db.pool)
        .await
        .unwrap();
    let (again, _, guard) = Db::connect(cfg).await.unwrap();
    guard.release().await;
    let usage: bool =
        sqlx::query_scalar("SELECT has_schema_privilege('headla_anon', 'auth', 'USAGE')")
            .fetch_one(&again.pool)
            .await
            .unwrap();
    again.pool.close().await;
    assert!(
        usage,
        "headla_anon may not use the auth schema after the start"
    );
}

#[tokio::test]
async fn maintenance_databases_are_refused() {
    let refused = reset_database(&with_database(&base_url(), "postgres"), None).await;
    assert!(matches!(refused, Err(DbError::BadDatabase(_))));
    let refused = ensure_database(&with_database(&base_url(), "template1"), None).await;
    assert!(matches!(refused, Err(DbError::BadDatabase(_))));
    assert!(matches!(
        reset_database("nonsense", None).await,
        Err(DbError::BadUrl(_))
    ));
}
