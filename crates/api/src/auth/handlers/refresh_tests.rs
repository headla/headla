//! Where the tokens of a session go: a browser gets the refresh token in the cookie only, an API client in the answer only. The rule of
//! who may have the cookie (issue #1119) is tested through the routes in `crates/api/tests/panel.rs`.

use super::*;
use crate::auth::handlers::support::{admin_token, state_over};
use headla_testkit::with_env;

fn tokens_for(access_token: &str, persistent: bool) -> Tokens {
    Tokens {
        access_token: access_token.into(),
        expires: 900_000,
        refresh_token: "r".repeat(8),
        refresh_secs: 86_400,
        persistent,
    }
}

/// The answer to a browser of the demo administrator, whose session was made with or without "Keep me signed in".
async fn browser(persistent: bool) -> Option<(Value, Extra)> {
    let mut answer = None;
    let slot = &mut answer;
    with_env(true, |env| async move {
        let s = state_over(env.offline_services());
        let access = admin_token(&s).await;
        let given = in_browser(&s, &tokens_for(&access, persistent), None).await;
        *slot = Some(given.expect("an administrator may use the admin"));
    })
    .await;
    answer
}

#[tokio::test]
async fn a_cookie_client_never_gets_the_refresh_token_in_the_answer() {
    let Some((body, headers)) = browser(true).await else {
        return;
    };
    assert!(body.get("refresh_token").is_none() && !body.to_string().contains("rrrrrrrr"));
    let cookie = headers
        .iter()
        .find(|(n, _)| *n == "set-cookie")
        .map(|(_, v)| v.clone());
    let cookie = cookie.unwrap_or_default();
    assert!(
        cookie.contains("rrrrrrrr") && cookie.contains("Max-Age=86400"),
        "{cookie}"
    );
    assert!(headers
        .iter()
        .any(|(n, v)| *n == "cache-control" && v == "no-store"));
}

#[tokio::test]
async fn without_keep_me_signed_in_the_cookie_is_a_session_cookie() {
    let Some((_, headers)) = browser(false).await else {
        return;
    };
    let cookie = headers
        .iter()
        .find(|(n, _)| *n == "set-cookie")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    assert!(
        cookie.contains("rrrrrrrr") && !cookie.contains("Max-Age"),
        "{cookie}"
    );
}

#[test]
fn an_api_client_gets_the_refresh_token_in_the_answer_and_no_cookie() {
    let (body, headers) = in_answer(&tokens_for("a", true));
    assert_eq!(body["refresh_token"], "rrrrrrrr");
    assert!(headers.iter().all(|(n, _)| *n != "set-cookie"));
}
