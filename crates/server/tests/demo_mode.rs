//! Demo mode through the real start-up and the real router (issue #102): every install makes its
//! own random demo passwords, they pass the password policy and sign in, nothing in the API shows
//! them, and the project says it is a demo. OWASP ASVS 5.0.0 V6.3.2; ETSI EN 303 645 provision
//! 5.1; CWE-1392.

mod common;

use headla::{start, Config, Started};
use serde_json::{json, Value};

/// A started demo project in a schema of its own (None when the tests run without a database).
async fn demo(id: u32) -> Option<Started> {
    on("127.0.0.1", id).await
}

/// The same project of a server that listens on `host`.
async fn on(host: &str, id: u32) -> Option<Started> {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return None;
    }
    let cfg = Config::for_check(std::process::id() + id, "demomode", true)
        .unwrap()
        .listening_at(host, 8800);
    Some(match start(&cfg).await {
        Ok(s) => s,
        Err(e) => panic!("could not start a demo project: {e}"),
    })
}

/// (status, raw body as text) of one request through the whole app; a JSON success answer is checked against the OpenAPI
/// document.
async fn call(
    s: &Started,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (u16, String) {
    let text = body.to_string();
    let services = s.services.clone();
    common::documented::call_text(services, (method, uri), token, &text).await
}

/// Fail when the raw answer text of `uri` holds a password hash or one of `passwords`, whatever its format.
fn hides_secrets(uri: &str, body: &str, passwords: &[String]) {
    assert!(!body.contains("argon2"), "{uri} shows a hash");
    assert!(
        passwords.iter().all(|p| !body.contains(p.as_str())),
        "{uri} shows a password"
    );
}

async fn login(s: &Started, email: &str, password: &str) -> (u16, String) {
    let body = json!({"email": email, "password": password});
    call(s, "POST", "/auth/login", None, body).await
}

/// Remove the schema and the cache keys of the test project.
async fn close(s: Started) {
    s.discard().await;
}

#[tokio::test]
async fn two_installs_get_different_passwords_that_sign_in_and_pass_the_policy() {
    let (Some(a), Some(b)) = (demo(1).await, demo(2).await) else {
        return;
    };
    let (pa, pb) = (a.demo.clone().unwrap(), b.demo.clone().unwrap());
    assert_ne!(pa, pb, "two installs must not share a demo password");
    for (role, email, password) in pa.logins() {
        assert!(password.chars().count() >= 15, "{role}: {password}");
        let (status, body) = login(&a, email, password).await;
        assert_eq!(status, 200, "{role} signs in with its own password: {body}");
        let (other, _) = login(&b, email, password).await;
        assert_eq!(
            other, 401,
            "{role}: another install's password does not work"
        );
    }
    close(a).await;
    close(b).await;
}

#[tokio::test]
async fn the_api_never_shows_a_demo_password_or_its_hash_and_says_it_is_a_demo() {
    let Some(a) = demo(3).await else { return };
    let passwords = a.demo.clone().unwrap();
    let (_, signed_in) = login(&a, "admin@example.com", &passwords.0[0]).await;
    let token = serde_json::from_str::<Value>(&signed_in).unwrap()["data"]["access_token"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    for uri in [
        "/users",
        "/users/me",
        "/settings",
        "/server/info",
        "/activity",
        "/roles",
    ] {
        let (status, body) = call(&a, "GET", uri, Some(&token), json!({})).await;
        assert_eq!(status, 200, "{uri}");
        hides_secrets(uri, &body, &passwords.0);
    }
    let (_, info) = call(&a, "GET", "/server/info", None, json!({})).await;
    let info: Value = serde_json::from_str(&info).unwrap();
    assert_eq!(info["data"]["demo"], json!(true));
    close(a).await;
}

/// Issue #1690: a project with accounts never gets demo content again. So the logins are shown when the content that follows the accounts
/// fails, and a later `--demo` start is refused and shows none. Closest test:
/// `two_installs_get_different_passwords_that_sign_in_and_pass_the_policy`, which calls `start`: that gives no passwords when it fails.
#[cfg(unix)]
#[tokio::test]
async fn demo_content_that_fails_still_shows_the_logins_and_the_next_start_shows_none() {
    use common::running::{files_of, Running, START};
    headla_testkit::with_env(false, |env| async move {
        // The first table of the content is made after the accounts, and it cannot be made twice.
        let run = |sql: &'static str| sqlx::query(sql).execute(&env.db.pool);
        run("CREATE TABLE articles ()").await.expect("made");
        let args = ["serve", "--demo", "--port", "0", "--no-workers"];
        let failed = Running::spawn(&args, &env.schema, &[]).ended_within(START);
        let said = &failed.said;
        assert_eq!(failed.status.code(), Some(1), "{said:?}");
        let why = |l: &String| l.starts_with("seeding demo content failed");
        assert!(said.iter().any(why), "{said:?}");
        for account in headla_core::demo::ACCOUNTS {
            let shown: Vec<_> = said.iter().filter(|l| l.contains(account.email)).collect();
            assert_eq!(shown.len(), 1, "{}: {said:?}", account.email);
            let password = shown[0].split_whitespace().last().unwrap_or_default();
            let caller = env.caller(account.email, password).await;
            assert!(caller.is_ok(), "{}: {caller:?}", account.email);
        }

        // Nobody can see these passwords again, so the next start stops instead of showing new ones that open no account.
        let next = Running::spawn(&args, &env.schema, &[]).ended_within(START);
        assert_eq!(next.status.code(), Some(1), "{:?}", next.said);
        let refused = |l: &String| l.contains("already has an administrator");
        assert!(next.said.iter().any(refused), "{:?}", next.said);
        let logins = |l: &String| l.contains("Demo logins") || l.contains("@example.com");
        assert!(!next.said.iter().any(logins), "{:?}", next.said);
        let _ = std::fs::remove_dir_all(files_of(&env.schema));
    })
    .await;
}

/// Issue #1503: a server that other machines can reach and that keeps its secret in its database says so in the settings, to an administrator
/// only, and one of this machine does not. The closest test, `the_api_never_shows_a_demo_password_or_its_hash_and_says_it_is_a_demo`, starts
/// a server of this machine and reads every answer for passwords.
#[tokio::test]
async fn the_settings_say_that_the_secret_is_in_the_database_to_an_administrator_only() {
    for (host, id, warned) in [("0.0.0.0", 6, true), ("127.0.0.1", 7, false)] {
        let Some(s) = on(host, id).await else { return };
        let passwords = s.demo.clone().unwrap();
        for (role, email, password) in passwords.logins() {
            let (_, signed_in) = login(&s, email, password).await;
            let signed_in: Value = serde_json::from_str(&signed_in).unwrap();
            let token = signed_in["data"]["access_token"].as_str().unwrap();
            let (_, read) = call(&s, "GET", "/settings", Some(token), json!({})).await;
            let told = warned && email == "admin@example.com";
            assert_eq!(
                read.contains("HEADLA_SECRET"),
                told,
                "{host} {role}: {read}"
            );
            if told {
                let read: Value = serde_json::from_str(&read).unwrap();
                let change = json!({"signin_image_side": "left"});
                let (status, saved) = call(&s, "PATCH", "/settings", Some(token), change).await;
                assert_eq!(status, 200, "{saved}");
                let saved: Value = serde_json::from_str(&saved).unwrap();
                let warning = |v: &Value| v["data"]["secret_warning"].clone();
                assert!(warning(&read).is_string());
                assert_eq!(warning(&saved), warning(&read));
            }
        }
        let (_, public) = call(&s, "GET", "/settings", None, json!({})).await;
        assert!(!public.contains("secret_warning"), "{public}");
        close(s).await;
    }
}

/// Issue #1719: a demo start killed half-way leaves its accounts but no finished project. Closest test:
/// `two_installs_get_different_passwords_that_sign_in_and_pass_the_policy`; it needs both starts to succeed, and here every later start is refused.
#[tokio::test]
async fn a_demo_that_was_not_finished_is_refused_with_the_way_out_and_shows_no_login() {
    let Some(first) = demo(4).await else { return };
    let cfg = Config::for_check(std::process::id() + 4, "demomode", true).unwrap();
    let change = |sql: &'static str| sqlx::query(sql).execute(&first.db.pool);
    // Killed after the accounts were saved, and killed before: only the roles are there.
    for (left, told) in [
        (
            "UPDATE headla_settings SET seeded = false, demo = false",
            "this project already has an administrator",
        ),
        ("DELETE FROM headla_users", "seeding demo content failed"),
    ] {
        change(left).await.expect("the half-made state");
        // An answer with `Started` would hold logins that do not work; the error is all that the terminal shows.
        let why = start(&cfg).await.map(|s| s.demo).expect_err(left);
        let why = why.to_string();
        assert!(why.contains(told), "{left}: {why}");
        assert!(why.contains("`headla db reset --demo`"), "{left}: {why}");
    }
    close(first).await;
}

/// Issue #1719: a finished demo starts again, and that start shows no logins. Closest test: the one above, whose starts are all refused.
#[tokio::test]
async fn a_finished_demo_starts_again_and_shows_no_login() {
    let Some(first) = demo(5).await else { return };
    let Some(again) = demo(5).await else { return };
    assert!(first.demo.is_some() && again.demo.is_none());
    again.db.pool.close().await;
    close(first).await;
}

// The scan must read the raw answer text: a body that is not JSON (#829, third round) still counts.
#[test]
#[should_panic(expected = "/settings shows a password")]
fn a_password_in_an_answer_that_is_not_json_fails_the_scan() {
    let passwords = [
        "first-Demo-pass-1".to_string(),
        "second-Demo-pass-2".to_string(),
    ];
    hides_secrets(
        "/settings",
        "note: second-Demo-pass-2 <not json",
        &passwords,
    );
}

#[test]
#[should_panic(expected = "/activity shows a hash")]
fn a_hash_in_an_answer_that_is_not_json_fails_the_scan() {
    hides_secrets("/activity", "hash=$argon2id$v=19$m=19456", &[]);
}
