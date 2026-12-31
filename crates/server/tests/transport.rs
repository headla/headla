//! Start-up refuses an unencrypted connection to another machine unless `HEADLA_ALLOW_PLAINTEXT`
//! names it (issue #73; OWASP ASVS 5.0.0 V12.3.1; RFC 8314 section 5.2). The refusal comes before
//! any connection is made, so these tests need no database.

use headla::{start, Config, StartError};

fn config(database_url: &str, redis_url: &str, allow: &str) -> Config {
    Config {
        database_url: database_url.into(),
        redis_url: redis_url.into(),
        allow_plaintext: allow.into(),
        ..Config::from_env().unwrap()
    }
}

async fn refusal(cfg: Config) -> String {
    match start(&cfg).await {
        Err(StartError::Plaintext(why)) => why,
        Err(other) => panic!("not the plaintext refusal: {other}"),
        Ok(_) => panic!("started"),
    }
}

#[tokio::test]
async fn a_remote_database_that_may_be_plain_stops_the_start_with_a_clear_message() {
    for mode in ["disable", "allow", "prefer"] {
        let url = format!("postgres://u:pw@db.example.com:5432/h?sslmode={mode}");
        let why = refusal(config(&url, "redis://127.0.0.1:6379", "")).await;
        assert!(
            why.contains("DATABASE_URL") && why.contains("db.example.com"),
            "{why}"
        );
        assert!(
            why.contains("HEADLA_ALLOW_PLAINTEXT") && why.contains("docs/connections.md"),
            "{why}"
        );
        assert!(
            !why.contains("pw"),
            "the password is not in the message: {why}"
        );
    }
    // Issue #1722: `hostaddr` is the machine that is reached, whatever the host is called, in the spelling PostgreSQL's driver reads.
    for query in [
        "hostaddr=10.0.0.5&sslmode=prefer",
        "sslmode=require&host%61ddr=10.0.0.5",
    ] {
        let url = format!("postgres://u:pw@localhost/h?{query}");
        let why = refusal(config(&url, "redis://127.0.0.1:6379", "")).await;
        assert!(
            why.contains("10.0.0.5") && why.contains("`postgres`") && !why.contains("pw"),
            "{why}"
        );
    }
    // Issue #1761: the mode that counts is the one the driver connects with: the last one, also as `ssl-mode` or with encoded letters.
    for query in [
        "sslmode=verify-full&sslmode=disable",
        "sslmode=verify-full&ssl-mode=disable",
        "sslmode=verify-full&%73slmode=disable",
    ] {
        let url = format!("postgres://u:pw@db.example.com/h?{query}");
        let why = refusal(config(&url, "redis://127.0.0.1:6379", "")).await;
        assert!(
            why.contains("db.example.com") && why.contains("sslmode=disable"),
            "{query}: {why}"
        );
    }
}

#[tokio::test]
async fn a_remote_redis_without_tls_stops_the_start_unless_named() {
    let local_db = "postgres://u@localhost/h";
    let why = refusal(config(
        local_db,
        "redis://:secret@cache.example.com:6379",
        "",
    ))
    .await;
    assert!(
        why.contains("REDIS_URL") && why.contains("cache.example.com") && why.contains("`redis`"),
        "{why}"
    );
    assert!(!why.contains("secret"), "{why}");
    // Naming a service that is not Redis changes nothing.
    let still = refusal(config(
        local_db,
        "redis://cache.example.com:6379",
        "postgres, smtp",
    ))
    .await;
    assert!(still.contains("REDIS_URL"), "{still}");
    // The service of the leaked passwords is held to the same rule by the address in the configuration (issue #1715).
    let pwned = Config {
        pwned_url: "http://pwned.example.com".into(),
        ..config(local_db, "redis://127.0.0.1:6379", "")
    };
    let why = refusal(pwned).await;
    assert!(
        why.contains("HEADLA_PWNED_URL") && why.contains("pwned.example.com"),
        "{why}"
    );
}

/// Issue #290: a store of the files over plain `http://` on another machine stops the start unless `HEADLA_ALLOW_PLAINTEXT` names
/// `files` or its host, and a driver that is not one stops it too, by name. Extends the refusals above with the files.
#[tokio::test]
async fn a_remote_file_store_over_plain_http_or_an_unknown_driver_stops_the_start() {
    use headla_services::files::choice::StorageChoice;
    let store = |driver: &str, endpoint: &str, allow: &str| {
        let read = |name: &str| match name {
            "HEADLA_FILES_DRIVER" => Some(driver.into()),
            "HEADLA_FILES_S3_ENDPOINT" => Some(endpoint.into()),
            "HEADLA_FILES_S3_SECRET_KEY" => Some("S3CR3T-sentinel".into()),
            n if n.starts_with("HEADLA_FILES_S3_") => Some("x".into()),
            _ => None,
        };
        Config {
            files_storage: StorageChoice::collect(read, read),
            ..config("postgres://u@localhost/h", "redis://127.0.0.1:6379", allow)
        }
    };
    let why = |cfg: Config| async move {
        match start(&cfg).await {
            Err(StartError::Files(why)) => why,
            Err(other) => format!("another refusal: {other}"),
            Ok(_) => "started".into(),
        }
    };
    let plain = why(store("s3", "http://minio.internal:9000", "")).await;
    assert!(
        plain.contains("HEADLA_FILES_S3_ENDPOINT")
            && plain.contains("`files`")
            && !plain.contains("S3CR3T"),
        "{plain}"
    );
    let unknown = why(store("ftp", "", "")).await;
    assert!(
        unknown.contains("HEADLA_FILES_DRIVER") && unknown.contains("local, s3"),
        "{unknown}"
    );
}

/// Issue #1491: a time limit for queries that cannot be read stops the start by name, before any connection is made, and one that can be
/// read is the limit of the started server. Beside the refusals above, whose closest one (the file store) is about another setting.
#[tokio::test]
async fn a_query_limit_that_is_no_number_stops_the_start_and_a_number_is_used() {
    let bad = Config {
        query_seconds: "soon".into(),
        ..config("postgres://u@localhost/h", "redis://127.0.0.1:6379", "")
    };
    match start(&bad).await {
        Err(StartError::QueryLimit(why)) => assert!(
            why.contains("HEADLA_QUERY_SECONDS") && why.contains("soon"),
            "{why}"
        ),
        Err(other) => panic!("another refusal: {other}"),
        Ok(_) => panic!("started"),
    }
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let good = Config {
        query_seconds: "7".into(),
        ..Config::for_check(std::process::id(), "query_limit", false).unwrap()
    };
    let started = start(&good).await.unwrap();
    let limit = sqlx::query_scalar::<_, String>("SELECT current_setting('statement_timeout')");
    let limit = headla_services::in_request(limit.fetch_one(&started.db.pool)).await;
    started.discard().await;
    assert_eq!(limit.unwrap(), "7s");
}

/// Issue #1317: only a public address that was given is checked. The one made from the address the server listens on may name a network
/// interface, as here, and the start goes on to the database (nothing listens on port 1). The closest test, the one of the query limit,
/// needs a database that answers.
#[tokio::test]
async fn a_public_address_made_from_the_listener_is_not_refused_as_a_given_one_is() {
    let with = |public_url_given| Config {
        public_url: "http://[fe80::1%eth0]:8800".into(),
        public_url_given,
        ..config("postgres://u@127.0.0.1:1/h", "redis://127.0.0.1:1", "links")
    };
    match start(&with(true)).await {
        Err(StartError::Edge(why)) => assert!(why.contains("HEADLA_PUBLIC_URL"), "{why}"),
        Err(other) => panic!("another refusal: {other}"),
        Ok(_) => panic!("started"),
    }
    // So does a header of the proxies that is neither of the two (issue #1858).
    let header = Config {
        proxy_header: "x-real-ip".into(),
        ..with(false)
    };
    match start(&header).await {
        Err(StartError::Edge(why)) => assert!(why.contains("HEADLA_PROXY_HEADER"), "{why}"),
        Err(other) => panic!("another refusal: {other}"),
        Ok(_) => panic!("started"),
    }
    let made = start(&with(false)).await;
    assert!(matches!(made, Err(StartError::Db(_))), "{:?}", made.err());
}

/// Services whose public address is `public_url`, with the outbox guarded as the server does.
fn services_at(env: &headla_testkit::Env, public_url: &str) -> headla_services::Services {
    use headla_core::transport::{links_problem, Allowed};
    use headla_mail::{JobOutbox, LinkGuard};
    let sender = JobOutbox::new(env.repos.outbox.clone(), env.mailer.clone());
    let guarded = LinkGuard::new(
        std::sync::Arc::new(sender),
        links_problem(public_url, true, &Allowed::default()),
    );
    let cache = std::sync::Arc::new(headla_cache::Cache::new(
        "redis://127.0.0.1:1",
        "headla:it:links:",
    ));
    headla_services::Services::new(
        env.repos.clone(),
        cache,
        headla_testkit::SECRET.to_vec(),
        std::sync::Arc::new(guarded),
        public_url.into(),
    )
}

#[tokio::test]
async fn no_invite_is_made_while_its_link_would_be_plain_http_to_another_machine() {
    headla_testkit::with_env(true, |env| async move {
        let invite = |email: &str| headla_services::users::Invite {
            email: email.into(),
            first_name: String::new(),
            last_name: String::new(),
            roles: vec!["editor".into()],
        };
        let admin = headla_core::Caller::system(None);
        let plain = services_at(&env, "http://cms.example.com");
        let refused = plain.users.invite(invite("one@example.com"), &admin).await;
        assert!(
            matches!(refused, Err(headla_core::ApiError::Conflict(_))),
            "{refused:?}"
        );
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM headla_outbox")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(rows, 0, "no message with a plain link was written");
        let secure = services_at(&env, "https://cms.example.com");
        assert!(secure
            .users
            .invite(invite("two@example.com"), &admin)
            .await
            .is_ok());
        let local = services_at(&env, "http://127.0.0.1:8800");
        assert!(
            local
                .users
                .invite(invite("three@example.com"), &admin)
                .await
                .is_ok(),
            "this machine is exempt"
        );
    })
    .await;
}
