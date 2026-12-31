//! The refresh cookie is written in one place, which asks first whether the person may use the admin (issue #1119), over the real tree
//! and on planted text. Closest existing test: `account_checks.rs`, which also pairs a write with a check in the same function; it finds
//! service functions by the right they ask for, and this rule finds functions of the API by the cookie they write.

use headla_arch::refresh_cookie::{writers, Writer};
use headla_arch::source_scan::rust_sources;

fn writer(at: &str, asks: bool) -> Writer {
    Writer {
        at: at.into(),
        asks,
    }
}

#[test]
fn the_refresh_cookie_is_written_in_one_place() {
    let all = writers(&rust_sources());
    let [only] = all.as_slice() else {
        panic!("one function writes the refresh cookie: {all:?}")
    };
    assert!(only.asks, "it asks `panel_allowed` first: {only:?}");
    let file = "crates/api/src/auth/handlers/refresh.rs:";
    assert!(
        only.at.starts_with(file) && only.at.ends_with(" browser_cookie"),
        "{only:?}"
    );
}

#[test]
fn planted_writers_are_found() {
    let planted = r#"use crate::http::cookie::{clear, set};
use crate::http::cookie;
async fn good(s: &AppState) {
    s.services.auth.panel_allowed(acc).await?;
    headers.push(cookie::set(name, token, age));
}
async fn late(s: &AppState) {
    headers.push(cookie::set(name, token, age));
    s.services.auth.panel_allowed(acc).await?;
}
fn handed_on() { write(cookie::set) }
fn by_name() -> String { format!("__Host-headla_refresh={token}") }
fn others() {
    // cookie::set( is only named here
    cookie::flow_set(name, secret, 60);
    cookie::clear(name);
    cookie::settle(name);
}
#[cfg(test)]
mod tests { fn t() { cookie::set(name, "x", None); } }
"#;
    let at = |path: &str| (path.to_string(), planted.to_string());
    let path = "crates/api/src/users/handlers.rs";
    let all = writers(&[
        at(path),
        at("crates/api/src/http/cookie.rs"),
        at("crates/services/src/auth/mod.rs"),
        at("crates/api/tests/panel.rs"),
    ]);
    assert_eq!(
        all,
        [
            writer(&format!("{path}:1 the_head_of_the_file"), false),
            writer(&format!("{path}:3 good"), true),
            writer(&format!("{path}:7 late"), false),
            writer(&format!("{path}:11 handed_on"), false),
            writer(&format!("{path}:12 by_name"), false),
        ]
    );
}
