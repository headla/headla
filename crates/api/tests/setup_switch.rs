//! `POST /setup` with the leaked-password switch (issue #1512), through the router: it answers `{"done": true}`, a second setup answers
//! 409, and the switch of the first one is what Settings shows. The closest test is
//! `a_browser_at_the_root_is_sent_to_the_admin_before_and_after_the_setup` (`root_address.rs`), which only reads the root before the
//! setup; the setup itself is run in `server/tests/setup.rs`, which cannot kill a mutant of this crate (the gate runs this crate's tests).
//!
//! And who may send it from a browser (issue #1862): the page of this server and a program, never a page of another website, nor
//! one that gives its own name the address of this server (issue #1891).

mod common;

use common::{exchange, send, sign_in, Answer};
use headla_testkit::http::request;
use headla_testkit::with_env;
use serde_json::json;
use std::sync::Arc;

const EMAIL: &str = "root@example.com";
const PASSWORD: &str = "a good one 12345";

#[tokio::test]
async fn the_setup_answers_done_once_and_keeps_the_switch_it_was_given() {
    with_env(false, |env| async move {
        let app = common::app(&env);
        let body = json!({"project_name": "Shop", "email": EMAIL, "password": PASSWORD, "check_breached_passwords": true}).to_string();
        // It takes the connections of a sign-in, also for its save, which is a task of its own (issue #1978).
        let others = env.take_connections_of_others().await;
        let (status, v) = send(&app, "POST", "/setup", None, &body).await;
        assert_eq!((status, v["data"]["done"].clone()), (200, json!(true)));
        drop(others);
        let (status, v) = send(&app, "POST", "/setup", None, &body).await;
        assert_eq!((status, v["code"].clone()), (409, json!("SETUP_CLOSED")));
        let token = sign_in(&app, EMAIL, PASSWORD).await;
        let (status, v) = send(&app, "GET", "/settings", Some(&token), "").await;
        let on = v["data"]["check_breached_passwords"].clone();
        assert_eq!((status, on), (200, json!(true)));
    })
    .await;
}

/// The server's own address in these tests, as the browser of an operator behind an SSH tunnel names it.
const HOST: &str = "localhost:8800";

/// The router of a project whose public address is `https://cms.example.com`.
fn public_app(env: &headla_testkit::Env) -> axum::Router {
    common::app_over(Arc::new(env.offline_services_at("https://cms.example.com")))
}

/// The answer to `method /setup` with these browser `headers`, sent to [`HOST`] unless they name another `host`.
async fn from_page(
    app: &axum::Router,
    method: &str,
    headers: &[(&'static str, &'static str)],
) -> Answer {
    let text = match method {
        "POST" => json!({"project_name": "Shop", "email": EMAIL, "password": PASSWORD}).to_string(),
        _ => String::new(),
    };
    let mut req = request(method, "/setup", None, &text);
    for (name, value) in [&[("host", HOST)], headers].concat() {
        req.headers_mut().insert(name, value.parse().unwrap());
    }
    exchange(app, req).await
}

/// A browser at a name that was pointed at this server after its page was loaded, which it calls same-origin (issue #1891).
async fn a_rebound_name_is_refused(env: &headla_testkit::Env) {
    let app = public_app(env);
    let rebound = ("host", "evil.example:8800");
    for browser in [
        &[rebound, ("origin", "http://evil.example:8800")][..],
        &[
            rebound,
            ("origin", "http://evil.example:8800"),
            ("sec-fetch-site", "same-origin"),
        ],
        &[rebound, ("sec-fetch-site", "same-origin")],
        &[rebound, ("sec-fetch-site", "none")],
    ] {
        let a = from_page(&app, "POST", browser).await;
        let (code, why) = (&a.body["code"], a.body["detail"].to_string());
        assert_eq!(
            (a.status, code),
            (403, &json!("PERMISSION_DENIED")),
            "{browser:?}"
        );
        assert!(why.contains("HEADLA_PUBLIC_URL"), "{browser:?}: {why}");
    }
}

// Closest test: `the_setup_answers_done_once_and_keeps_the_switch_it_was_given` (above). It sends no browser header and uses its one setup
// up; this one needs a project of its own for each sender that is let in, and none after the refused ones.
#[tokio::test]
async fn a_page_of_another_website_cannot_make_the_first_administrator() {
    with_env(false, |env| async move {
        let app = common::app(&env);
        for foreign in [
            &[("origin", "https://evil.example")][..],
            &[("origin", "http://localhost:3000")],
            &[("origin", "null")],
            &[("sec-fetch-site", "cross-site")],
            &[("sec-fetch-site", "same-site")],
            &[
                ("origin", "http://localhost:8800"),
                ("sec-fetch-site", "cross-site"),
            ],
        ] {
            let a = from_page(&app, "POST", foreign).await;
            let code = a.body["code"].clone();
            assert_eq!(
                (a.status, code),
                (403, json!("PERMISSION_DENIED")),
                "{foreign:?}"
            );
        }
        a_rebound_name_is_refused(&env).await;
        let (_, v) = send(&app, "GET", "/setup", None, "").await;
        assert_eq!(v["data"]["needed"], json!(true), "no account was made");
    })
    .await;
    for own in [
        &[][..],
        &[
            ("origin", "http://localhost:8800"),
            ("sec-fetch-site", "same-origin"),
        ],
        &[("sec-fetch-site", "none")],
        // Every name that can be this server's own, and a program, which may use any (issue #1891).
        &[
            ("host", "127.0.0.1:8800"),
            ("origin", "http://127.0.0.1:8800"),
        ],
        &[("host", "[::1]:8800"), ("origin", "http://[::1]:8800")],
        &[
            ("host", "cms.example.com"),
            ("origin", "https://cms.example.com"),
        ],
        &[("host", "evil.example:8800")],
    ] {
        with_env(false, |env| async move {
            let a = from_page(&public_app(&env), "POST", own).await;
            assert_eq!(
                (a.status, &a.body["data"]["done"]),
                (200, &json!(true)),
                "{own:?}"
            );
        })
        .await;
    }
}

// Closest test: `a_page_of_another_website_cannot_make_the_first_administrator` (above), which reads the refusals; this one reads what a
// browser asks before it sends anything, and another route next to it, which keeps its permission.
#[tokio::test]
async fn the_setup_gives_no_website_a_permission_to_call_it() {
    with_env(false, |env| async move {
        let app = common::app(&env);
        let asked = [
            ("origin", "https://evil.example"),
            ("access-control-request-method", "POST"),
            ("access-control-request-headers", "content-type"),
        ];
        for method in ["OPTIONS", "GET", "POST"] {
            let a = from_page(&app, method, &asked).await;
            let given: Vec<_> = a.headers.iter().map(|(n, _)| n.as_str()).collect();
            let given = given.iter().find(|n| n.starts_with("access-control-"));
            assert_eq!(given, None, "{method}");
        }
        let mut other = request("OPTIONS", "/auth/login", None, "");
        for (name, value) in asked {
            other.headers_mut().insert(name, value.parse().unwrap());
        }
        let other = exchange(&app, other).await;
        assert_eq!(other.all("access-control-allow-origin"), ["*"]);
    })
    .await;
}
