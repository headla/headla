//! The verdict on the refresh cookie WebKit holds (issue #390).
//!
//! The closest step test is the `cookie` step (cookie.rs), which checks the same flags in Chromium; it has no unit tests and reads
//! the cookie through the Chromium protocol, so the WebDriver form of the cookie is tested here.

use super::*;
use serde_json::json;

fn refresh(secure: bool, same_site: &str) -> Value {
    json!({"name": "headla_refresh", "value": "ab12", "path": "/", "domain": "127.0.0.1",
        "secure": secure, "httpOnly": true, "sameSite": same_site})
}

#[test]
fn at_a_plain_http_address_the_cookie_is_kept_without_secure() {
    let other = json!({"name": "theme", "value": "dark", "path": "/", "secure": false, "httpOnly": false});
    let said = verdict(&[other, refresh(false, "Strict")], false);
    assert!(
        said.as_deref().is_ok_and(|s| s.contains("headla_refresh")),
        "{said:?}"
    );
}

#[test]
fn a_secure_cookie_at_http_or_a_loose_one_is_a_fault() {
    let secure = verdict(&[refresh(true, "Strict")], false);
    assert!(secure.is_err_and(|e| e.contains("Secure true")));
    let lax = verdict(&[refresh(false, "Lax")], false);
    assert!(lax.is_err_and(|e| e.contains("Lax")));
    let mut readable = refresh(false, "Strict");
    readable["httpOnly"] = json!(false);
    assert!(verdict(&[readable], false).is_err());
}

#[test]
fn no_refresh_cookie_is_a_fault_and_https_wants_the_prefixed_secure_one() {
    let none = verdict(&[], false);
    assert!(none.is_err_and(|e| e.contains("no headla_refresh cookie")));
    let mut host = refresh(true, "Strict");
    host["name"] = json!("__Host-headla_refresh");
    assert!(verdict(&[host], true).is_ok());
}

#[tokio::test]
#[ignore = "starts a server in this process (PostgreSQL and Redis) and WebKit; the cloud runs it"]
async fn webkit_signs_in_reloads_and_stays_signed_in_at_plain_http() {
    let (t, base) = crate::runner::local().await.unwrap();
    assert!(base.starts_with("http://127.0.0.1:"), "{base}");
    let mut r = crate::report::Report::default();
    let c = crate::steps::Ctx {
        admin: None,
        target: &t,
        base: &base,
    };
    (AUTO[0].run)(c, &mut r).await;
    let step = r.steps.iter().find(|s| s.name == "webkit-session").unwrap();
    assert!(step.passed, "{}", step.detail);
}
