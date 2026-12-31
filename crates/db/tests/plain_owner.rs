//! A project starts on an empty database with a database user that is no superuser: the owner of the database with `CREATEROLE`, as on a
//! managed PostgreSQL (issue #1525), also beside another project whose user made the roles of Headla (issue #1455). A new file: the closest test, `an_empty_schema_gets_every_system_table` in `migrations.rs`, starts on
//! an empty schema too, but every step of it runs as the superuser of `DATABASE_URL`, who may give a function to any role.

use headla_db::{Account, Db, DbConfig, DEFAULT_DATABASE_URL, REQUEST_LIMIT};
use headla_testroot::cluster::Cluster;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection, PgConnection};

async fn run(conn: &mut PgConnection, sql: String) {
    let done = sqlx::raw_sql(AssertSqlSafe(sql.clone()))
        .execute(conn)
        .await;
    assert!(done.is_ok(), "{sql}: {done:?}");
}

/// Start the project at `url` once, in `schema`.
async fn start(url: &str, schema: Option<String>) -> Result<Db, String> {
    let cfg = DbConfig {
        database_url: url.into(),
        pg_schema: schema,
        ca_file: None,
        request_limit: REQUEST_LIMIT,
    };
    let (db, _, guard) = Db::connect(&cfg).await.map_err(|e| e.to_string())?;
    guard.release().await;
    Ok(db)
}

/// What `headla_retention` owns and may do in the schema of a started project.
#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Retention {
    functions: Vec<String>,
    may_use: bool,
    may_create: bool,
}

/// It owns the two functions that remove old entries, and may use the schema but create nothing in it.
fn expected() -> Retention {
    let functions = ["headla_forget_activity", "headla_forget_security_events"];
    Retention {
        functions: functions.map(String::from).to_vec(),
        may_use: true,
        may_create: false,
    }
}

/// Start the project twice as the plain user, and read what the role that removes old entries has after it.
async fn started_twice(url: &str) -> Result<Retention, String> {
    start(url, None).await?.pool.close().await;
    let db = start(url, None).await?;
    let retention = sqlx::query_as(
        "SELECT array(SELECT proname::text FROM pg_proc WHERE proowner = 'headla_retention'::regrole ORDER BY proname) AS functions,
                has_schema_privilege('headla_retention', 'public', 'USAGE') AS may_use,
                has_schema_privilege('headla_retention', 'public', 'CREATE') AS may_create",
    )
    .fetch_one(&db.pool)
    .await
    .map_err(|e| e.to_string());
    db.pool.close().await;
    retention
}

/// What the first three starts of `user` say: the roles they lack when they are given `headla_retention`, `headla_anon` and
/// `headla_authenticated` one after another.
fn sentences(user: &str) -> [Option<String>; 3] {
    [
        "headla_anon, headla_authenticated, headla_retention",
        "headla_anon, headla_authenticated",
        "headla_authenticated",
    ]
    .map(|roles| {
        Some(format!(
            "the database user {user} may not use roles that Headla needs and that this PostgreSQL server already has; \
             a superuser has to run: GRANT {roles} TO {user} WITH ADMIN OPTION, SET TRUE"
        ))
    })
}

#[tokio::test]
async fn a_database_owner_who_is_no_superuser_starts_a_project() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into());
    let name = format!("headla_it_owner_{}", std::process::id());
    // The roles of Headla belong to the whole server. A first start makes sure they are there, whichever test runs first.
    let db = start(&url, Some(name.clone())).await.expect("DATABASE_URL");
    let mut admin = db.pool.acquire().await.unwrap().detach();
    db.pool.close().await;
    run(
        &mut admin,
        format!(
            "DROP SCHEMA {name} CASCADE; CREATE ROLE {name} LOGIN NOSUPERUSER CREATEROLE PASSWORD '{name}'"
        ),
    )
    .await;
    run(&mut admin, format!("CREATE DATABASE {name} OWNER {name}")).await;

    let server: PgConnectOptions = url.parse().unwrap();
    let plain = format!(
        "postgres://{name}:{name}@{}:{}/{name}",
        server.get_host(),
        server.get_port()
    );
    // Issue #1455: the roles are there and another user made them. A start names the statement that is missing, and goes on after it.
    // Issue #1800: a user who was given them without the right to switch to them lacks them just the same, and the statement mends that.
    let member = format!(
        "GRANT headla_anon, headla_authenticated, headla_retention TO {name} WITH SET FALSE"
    );
    run(&mut admin, member).await;
    let mut told = Vec::new();
    for given in ["headla_retention", "headla_anon", "headla_authenticated"] {
        told.push(start(&plain, None).await.err());
        let grant = format!("GRANT {given} TO {name} WITH ADMIN OPTION, SET TRUE");
        run(&mut admin, grant).await;
    }
    let started = started_twice(&plain).await;
    // Only a migration needs the role of old entries: without it the project still starts, and another fault of a migration keeps its text.
    run(
        &mut admin,
        format!("REVOKE headla_retention FROM {name} CASCADE"),
    )
    .await;
    let without = start(&plain, None).await.err();
    let mut own = PgConnection::connect(&plain).await.unwrap();
    run(&mut own, "UPDATE _sqlx_migrations SET checksum = ''".into()).await;
    own.close().await.unwrap();
    let changed = start(&plain, None).await.err().unwrap_or_default();

    run(&mut admin, format!("DROP DATABASE {name} WITH (FORCE)")).await;
    run(
        &mut admin,
        format!("DROP OWNED BY {name}; DROP ROLE {name}"),
    )
    .await;
    admin.close().await.unwrap();
    assert_eq!(told, sentences(&name));
    assert_eq!(started, Ok(expected()));
    assert_eq!(without, None);
    assert!(changed.contains("has been modified"), "{changed}");
}

/// The first start on a new server: the plain user itself makes the roles of Headla and grants them to itself (issue #1537). The test above
/// cannot be extended: roles belong to the whole server, and on the shared one another test has made them already, so it hands them over.
#[tokio::test]
async fn a_database_owner_who_is_no_superuser_makes_the_roles_of_headla() {
    let Some((cluster, url)) = Cluster::owned_by_a_plain_user("roles") else {
        return;
    };
    assert_eq!(started_twice(&url).await, Ok(expected()));

    // Issue #1504: the rights of the account beyond the ones this start needed, and whether the database is on this machine.
    let account = |name: &str, needless: &[&'static str], local| Account {
        name: name.into(),
        needless: needless.to_vec(),
        local,
    };
    let elsewhere = cluster.url("postgres", "0.0.0.0", "headla");
    let socket = format!("{elsewhere}?host={}", cluster.file("").display());
    let all = ["SUPERUSER", "BYPASSRLS"];
    for (url, expected) in [
        (url, account("headla", &[], true)),
        (elsewhere, account("postgres", &all, false)),
        (socket, account("postgres", &all, true)),
    ] {
        let db = start(&url, None).await.unwrap();
        assert_eq!(db.account().await.unwrap(), expected, "{url}");
        db.pool.close().await;
    }

    // Issue #1455: the second project of `docs/install.md` starts beside this one, and its user cannot open the database of this one.
    cluster.run_example_of("install.md");
    let shop = cluster.url("shop", "127.0.0.1", "shop");
    assert_eq!(started_twice(&shop).await, Ok(expected()));
    let other = cluster.url("shop", "127.0.0.1", "headla");
    let refused = start(&other, None).await.unwrap_err();
    assert!(refused.contains("permission denied"), "{refused}");

    // Issue #1800: a user who may hand a role out but not switch to it lets itself switch at the start.
    let closed = "GRANT headla_anon TO shop WITH SET FALSE";
    assert_eq!(cluster.psql(&[closed]), Ok(()));
    let mut own = PgConnection::connect(&shop).await.unwrap();
    run(&mut own, closed.into()).await;
    start(&shop, None).await.unwrap().pool.close().await;
    run(&mut own, "SET ROLE headla_anon".into()).await;
}
