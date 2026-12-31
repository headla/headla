//! No step of the self-test renews the browser's session from a live page of the admin (issue #1298), over the real tree and on planted
//! text. Closest existing test: `cookie_paths.rs`, which holds the admin's own requests to two lists; it cannot be extended, because the
//! self-test sends its requests with scripts and may name the path without sending anything.

use headla_arch::source_scan::rust_sources;
use headla_arch::step_renewals::{faults, ALLOWED};

#[test]
fn no_step_renews_the_session_from_a_live_page_of_the_admin() {
    let sources = rust_sources();
    let found = faults(&sources);
    assert!(
        found.is_empty(),
        "a renewal sent from a page of the admin can run beside the admin's own and end the session; reload the page instead, or send it \
         from {ALLOWED}: {found:#?}"
    );
    let allowed = sources.iter().find(|(path, _)| path == ALLOWED);
    assert!(
        allowed.is_some_and(|(_, text)| text.contains("'/auth/refresh'")),
        "{ALLOWED} sends no renewal any more: take it off the rule"
    );
}

#[test]
fn a_planted_renewal_is_found_and_what_sends_nothing_from_the_browser_is_not() {
    let planted = r##"// fetch('/auth/refresh') is a comment
async fn held(a: &Admin) { a.hold("/auth/refresh").await }
async fn api(t: &Target) {
    t.call(Request::new(
        "POST",
        "/auth/refresh",
    ))
    .await
}
async fn script(a: &Admin) { a.eval("fetch('/auth/refresh', {method: 'POST'})").await }
async fn helper(a: &Admin) {
    a.eval(&fetch("/auth/refresh", json, &[])).await
}
const RENEW: &str = r#"/auth/refresh"#;
#[cfg(test)]
mod tests { fn t() { ask("/auth/refresh"); } }
"##;
    let at = |path: &str| (path.to_string(), planted.to_string());
    let file = "crates/check/src/steps/settings/appearance.rs";
    let sources = [at(file), at(ALLOWED), at("admin/src/api/renewal.rs")];
    assert_eq!(
        faults(&sources),
        [
            format!("{file}:10"),
            format!("{file}:12"),
            format!("{file}:14")
        ]
    );
}
