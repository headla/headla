//! What `reset_project` does with the id of the project (issue #1863) when it cannot be kept. The closest test,
//! `reset_gives_an_empty_database` in `reset.rs`, keeps an id that is there; that file has no room for these cases (300 lines).

use headla_db::{reset_project, DbConfig, DbError, DEFAULT_DATABASE_URL, REQUEST_LIMIT};
use sqlx::{Connection, PgConnection};

/// The settings of a project in the database `name` of the test server.
fn project(name: &str, schema: Option<&str>) -> DbConfig {
    let base = std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into());
    let (server, _) = base.rsplit_once('/').unwrap();
    DbConfig {
        database_url: format!("{server}/{name}"),
        pg_schema: schema.map(String::from),
        ca_file: None,
        request_limit: REQUEST_LIMIT,
    }
}

async fn run(cfg: &DbConfig, sql: String) {
    let mut conn = PgConnection::connect(&cfg.database_url).await.unwrap();
    let done = sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&mut conn);
    done.await.unwrap();
    conn.close().await.unwrap();
}

async fn is_there(cfg: &DbConfig, name: &str) -> bool {
    let mut conn = PgConnection::connect(&cfg.database_url).await.unwrap();
    let there =
        sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL OR to_regnamespace($1) IS NOT NULL");
    let there = there.bind(name).fetch_one(&mut conn).await.unwrap();
    conn.close().await.unwrap();
    there
}

fn skipped() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

#[tokio::test]
async fn an_id_that_cannot_be_read_stops_the_reset_before_the_database_is_dropped() {
    if skipped() {
        return;
    }
    let name = format!("headla_it_reset_id_{}", std::process::id());
    let cfg = project(&name, None);
    assert_eq!(reset_project(&cfg).await.unwrap(), name, "none was there");
    // Without a project, and with one from before the id, there is nothing to keep.
    for before in ["", "CREATE TABLE headla_settings AS SELECT 1 AS id"] {
        run(&cfg, format!("CREATE TABLE kept (none int); {before}")).await;
        assert_eq!(reset_project(&cfg).await.unwrap(), name);
        assert!(!is_there(&cfg, "kept").await, "{before}");
    }
    let broken = "CREATE TABLE kept AS SELECT 0 AS none; \
        CREATE VIEW headla_settings AS SELECT 1 AS id, 1 / none AS project_id FROM kept";
    run(&cfg, broken.into()).await;
    let refused = reset_project(&cfg).await.unwrap_err().to_string();
    assert!(refused.contains("nothing was dropped"), "{refused}");
    assert!(is_there(&cfg, "kept").await);
    // A database that is there and lets nobody in.
    let server = project("postgres", None);
    let closed = format!("ALTER DATABASE \"{name}\" ALLOW_CONNECTIONS false");
    run(&server, closed).await;
    let refused = reset_project(&cfg).await;
    assert!(
        matches!(refused, Err(DbError::Connect { .. })),
        "{refused:?}"
    );
    run(
        &server,
        format!("ALTER DATABASE \"{name}\" ALLOW_CONNECTIONS true"),
    )
    .await;
    assert!(is_there(&cfg, "kept").await);
    let drop = format!("DROP DATABASE \"{name}\" WITH (FORCE)");
    run(&server, drop).await;
}

#[tokio::test]
async fn a_database_whose_name_is_refused_gets_no_schema() {
    if skipped() {
        return;
    }
    let schema = format!("headla_it_refused_{}", std::process::id());
    let cfg = project("postgres", Some(&schema));
    let refused = reset_project(&cfg).await;
    assert!(matches!(refused, Err(DbError::BadDatabase(_))));
    assert!(!is_there(&cfg, &schema).await, "{schema} was made");
}
