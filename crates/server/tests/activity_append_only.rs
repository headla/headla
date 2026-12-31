//! The activity list cannot be changed (issue #80; OWASP Logging Cheat Sheet, "Attacks on Logs",
//! "Integrity"; ASVS 5.0.0 V16.4.2): a trigger refuses UPDATE, DELETE and TRUNCATE for the connection
//! user the application runs as, the request roles have no right to try, and the one way an entry
//! goes is the retention function, which the job calls and the request roles cannot.

use headla_testkit::{with_env, Env};

async fn count(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM headla_activity")
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// The error text of a statement that must fail, and its SQLSTATE.
async fn refused(env: &Env, sql: &'static str) -> (String, String) {
    let err = sqlx::query(sql).execute(&env.db.pool).await.unwrap_err();
    let state = err
        .as_database_error()
        .and_then(|d| d.code().map(|c| c.to_string()))
        .unwrap_or_default();
    (err.to_string(), state)
}

async fn add(env: &Env, action: &str, days_ago: i32) {
    sqlx::query(
        "INSERT INTO headla_activity (action, collection, item, \"timestamp\")
         VALUES ($1, 'test', '1', now() - make_interval(days => $2))",
    )
    .bind(action)
    .bind(days_ago)
    .execute(&env.db.pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn an_update_a_delete_and_a_truncate_of_the_list_fail_for_the_application() {
    with_env(true, |env| async move {
        add(&env, "marker", 0).await;
        let before = count(&env).await;
        assert!(before >= 1);
        for sql in [
            "UPDATE headla_activity SET action = 'forged'",
            "DELETE FROM headla_activity",
            "DELETE FROM headla_activity WHERE action = 'marker'",
            "TRUNCATE headla_activity",
        ] {
            let (text, state) = refused(&env, sql).await;
            assert!(text.contains("append-only"), "{sql}: {text}");
            assert_eq!(state, "42501", "{sql}");
        }
        assert_eq!(count(&env).await, before, "nothing changed");
        let forged: i64 =
            sqlx::query_scalar("SELECT count(*) FROM headla_activity WHERE action = 'forged'")
                .fetch_one(&env.db.pool)
                .await
                .unwrap();
        assert_eq!(forged, 0);
        // Adding is what the list is for.
        add(&env, "another", 0).await;
        assert_eq!(count(&env).await, before + 1);
    })
    .await;
}

#[tokio::test]
async fn the_request_roles_cannot_change_the_list_or_run_the_retention_function() {
    with_env(true, |env| async move {
        let before = count(&env).await;
        for role in [
            headla_core::DB_AUTHENTICATED_ROLE,
            headla_core::DB_ANON_ROLE,
        ] {
            for statement in [
                "UPDATE headla_activity SET action = 'forged'",
                "DELETE FROM headla_activity",
                "TRUNCATE headla_activity",
                "SELECT headla_forget_activity(now() + interval '1 day')",
            ] {
                let mut tx = env.db.pool.begin().await.unwrap();
                sqlx::query(sqlx::AssertSqlSafe(format!("SET LOCAL ROLE {role}")))
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                let err = sqlx::query(sqlx::AssertSqlSafe(statement.to_string()))
                    .execute(&mut *tx)
                    .await
                    .unwrap_err();
                let state = err
                    .as_database_error()
                    .and_then(|d| d.code().map(|c| c.to_string()));
                assert_eq!(
                    state.as_deref(),
                    Some("42501"),
                    "{role}: {statement}: {err}"
                );
            }
        }
        assert_eq!(count(&env).await, before);
    })
    .await;
}

#[tokio::test]
async fn the_retention_removes_old_entries_and_only_those() {
    with_env(true, |env| async move {
        add(&env, "ancient", 800).await;
        add(&env, "old", 400).await;
        add(&env, "recent", 3).await;
        let before = count(&env).await;
        let gone = env
            .repos
            .activity
            .forget_older_than(365, None)
            .await
            .unwrap();
        assert_eq!(gone, 2, "the two entries older than a year");
        assert_eq!(count(&env).await, before - 2);
        let left: Vec<String> = sqlx::query_scalar(
            "SELECT action FROM headla_activity WHERE collection = 'test' ORDER BY id",
        )
        .fetch_all(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(left, ["recent"]);
        assert_eq!(
            env.repos
                .activity
                .forget_older_than(365, None)
                .await
                .unwrap(),
            0,
            "nothing more to remove"
        );
        // The list is still closed to everything else.
        let (text, _) = refused(&env, "DELETE FROM headla_activity").await;
        assert!(text.contains("append-only"), "{text}");
    })
    .await;
}
