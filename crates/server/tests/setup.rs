//! First-run setup through the real router and PostgreSQL: an empty project
//! refuses everything but the setup, the setup makes the first superuser, and it
//! closes for good. Demo logins exist only in a project made with demo content.

mod common;

use headla_testkit::http::{answer, request};
use headla_testkit::with_env;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

type Services = Arc<headla_services::Services>;

async fn send(
    s: &Services,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (u16, Value) {
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let req = request(method, uri, token, &text);
    let (status, kind, v) = answer(headla::service(s.clone()).oneshot(req).await.unwrap()).await;
    common::documented::check(method, uri, (status, &kind), &v);
    (status, v)
}

fn setup_body(email: &str, password: &str) -> Value {
    json!({"project_name": "Corner Shop", "email": email, "password": password})
}

#[tokio::test]
async fn an_empty_project_refuses_everything_but_the_setup_and_the_ping() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        let (st, v) = send(&s, "GET", "/setup", None, Value::Null).await;
        assert_eq!((st, v["data"]["needed"].clone()), (200, json!(true)));
        let (st, v) = send(&s, "GET", "/server/ping", None, Value::Null).await;
        assert_eq!((st, v), (200, json!("pong")));
        for (method, uri) in [
            ("GET", "/items/articles"),
            ("GET", "/settings"),
            ("GET", "/users/me"),
            ("GET", "/server/health"),
            ("GET", "/nowhere"),
            ("POST", "/auth/login"),
            ("GET", "/tokens"),
        ] {
            let (st, v) = send(&s, method, uri, None, Value::Null).await;
            assert_eq!(
                (st, v["code"].clone()),
                (403, json!("SETUP_REQUIRED")),
                "{uri}"
            );
            assert_eq!(v["instance"], uri.split('?').next().unwrap_or(uri));
        }
        // No demo logins exist in a project that was not asked for them.
        let (st, v) = send(
            &s,
            "POST",
            "/setup",
            None,
            setup_body("admin@example.com", "setup-pass-quartz-9183"),
        )
        .await;
        assert_eq!(st, 200, "{v}");
        let count: (i64,) = sqlx::query_as("SELECT count(*) FROM headla_users")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(count.0, 1, "only the first superuser");
    })
    .await;
}

#[tokio::test]
async fn setup_checks_the_password_policy_and_names_the_field() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        for (password, field) in [
            ("short1", "password"),
            ("twelve chars", "password"),
            ("corner shop 2026 2026", "password"),
        ] {
            let (st, v) = send(
                &s,
                "POST",
                "/setup",
                None,
                setup_body("root@example.com", password),
            )
            .await;
            assert_eq!(
                (st, v["errors"][0]["field"].clone()),
                (400, json!(field)),
                "{password}"
            );
        }
        let (st, v) = send(
            &s,
            "POST",
            "/setup",
            None,
            json!({"project_name": " ", "email": "root@example.com", "password": "a good one 12345"}),
        )
        .await;
        assert_eq!(
            (st, v["errors"][0]["field"].clone()),
            (400, json!("project_name"))
        );
        let (st, v) = send(&s, "GET", "/setup", None, Value::Null).await;
        assert_eq!(
            (st, v["data"]["needed"].clone(), v["data"]["password_min_length"].clone()),
            (200, json!(true), json!(15)),
            "a refused setup changes nothing, and the page is told the minimum"
        );
        // Issue #65: no composition rule. A 16-character passphrase of lower-case words passes.
        let (st, v) = send(&s, "POST", "/setup", None, setup_body("root@example.com", "plain words only")).await;
        assert_eq!(st, 200, "{v}");
    })
    .await;
}

/// Run the setup as Root and sign in; returns the access token.
async fn set_up_and_sign_in(s: &Services) -> String {
    let body = setup_body("Root@Example.com", "a good one 12345");
    let (st, _) = send(s, "POST", "/setup", None, body).await;
    assert_eq!(st, 200);
    let login = json!({"email": "root@example.com", "password": "a good one 12345"});
    let (st, v) = send(s, "POST", "/auth/login", None, login).await;
    assert_eq!(st, 200, "{v}");
    v["data"]["access_token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn setup_creates_the_first_superuser_who_can_sign_in() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        let token = set_up_and_sign_in(&s).await;
        let (st, me) = send(&s, "GET", "/users/me", Some(&token), Value::Null).await;
        assert_eq!((st, me["data"]["superuser"].clone()), (200, json!(true)));
        let (st, v) = send(&s, "GET", "/settings", None, Value::Null).await;
        let name = v["data"]["project_name"].clone();
        assert_eq!((st, name), (200, json!("Corner Shop")));
        // The setup is in the activity list.
        let uri = "/activity?collection=project";
        let (_, v) = send(&s, "GET", uri, Some(&token), Value::Null).await;
        assert_eq!(v["data"][0]["item"], "setup");
    })
    .await;
}

// Closest test: `setup_creates_the_first_superuser_who_can_sign_in` (above); it runs the setup with the fixed body of
// `set_up_and_sign_in`, which cannot carry the switch, and it does not read the stored setting.
#[tokio::test]
async fn the_setup_stores_the_breach_check_switch_and_leaves_it_off_without_the_field() {
    for (field, stored) in [(Some(true), true), (None, false)] {
        with_env(false, |env| async move {
            let s = Arc::new(env.offline_services());
            let mut body = setup_body("Root@Example.com", "a good one 12345");
            if let Some(on) = field {
                body["check_breached_passwords"] = json!(on);
            }
            let (st, v) = send(&s, "POST", "/setup", None, body).await;
            assert_eq!(st, 200, "{v}");
            let login = json!({"email": "root@example.com", "password": "a good one 12345"});
            let (_, v) = send(&s, "POST", "/auth/login", None, login).await;
            let token = v["data"]["access_token"].as_str().unwrap().to_string();
            let (st, v) = send(&s, "GET", "/settings", Some(&token), Value::Null).await;
            assert_eq!(
                (st, v["data"]["check_breached_passwords"].clone()),
                (200, json!(stored))
            );
        })
        .await;
    }
}

#[tokio::test]
async fn setup_is_closed_for_good_for_anyone_signed_in_or_not() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        let token = set_up_and_sign_in(&s).await;
        for token in [None, Some(token.as_str())] {
            let body = setup_body("evil@example.com", "another one 456");
            let (st, v) = send(&s, "POST", "/setup", token, body).await;
            assert_eq!((st, v["code"].clone()), (409, json!("SETUP_CLOSED")));
        }
        let (_, v) = send(&s, "GET", "/setup", None, Value::Null).await;
        assert_eq!(v["data"]["needed"], json!(false));
        let login = json!({"email": "evil@example.com", "password": "another one 456"});
        let (st, _) = send(&s, "POST", "/auth/login", None, login).await;
        assert_eq!(st, 401, "the second setup made no account");
    })
    .await;
}

#[tokio::test]
async fn two_setups_at_once_make_exactly_one_superuser() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        let a = send(
            &s,
            "POST",
            "/setup",
            None,
            setup_body("one@example.com", "a good one 12345"),
        );
        let b = send(
            &s,
            "POST",
            "/setup",
            None,
            setup_body("two@example.com", "a good one 45678"),
        );
        let ((sa, _), (sb, _)) = tokio::join!(a, b);
        let mut statuses = [sa, sb];
        statuses.sort();
        assert_eq!(statuses, [200, 409]);
        let count: (i64,) = sqlx::query_as("SELECT count(*) FROM headla_users")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(count.0, 1);
    })
    .await;
}

#[tokio::test]
async fn demo_content_never_lands_in_a_project_that_has_a_superuser() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        let (st, _) = send(
            &s,
            "POST",
            "/setup",
            None,
            setup_body("root@example.com", "a good one 12345"),
        )
        .await;
        assert_eq!(st, 200);
        let passwords = headla_testkit::demo_passwords();
        let saved = || panic!("no account was made");
        let seeded = env.services.seed(&passwords, &saved).await;
        assert_eq!(seeded, Ok(false), "the demo logins were not saved");
        let count: (i64,) = sqlx::query_as("SELECT count(*) FROM headla_users")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(count.0, 1, "seeding a set-up project does nothing");
    })
    .await;
}

#[tokio::test]
async fn a_project_made_with_demo_content_is_already_set_up() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (_, v) = send(&s, "GET", "/setup", None, Value::Null).await;
        assert_eq!(v["data"]["needed"], json!(false));
        let (st, _) = send(
            &s,
            "POST",
            "/setup",
            None,
            setup_body("x@example.com", "a good one 12345"),
        )
        .await;
        assert_eq!(st, 409);
        let (st, _) = send(&s, "GET", "/items/articles", None, Value::Null).await;
        assert_eq!(st, 200);
    })
    .await;
}
