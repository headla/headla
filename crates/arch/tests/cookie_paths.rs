//! Every `/auth/` path of the admin is in the list of those that set or clear the refresh cookie, which wait for a running renewal, or in
//! the list of those that never touch it, with a reason (issue #1230), over the real tree and on planted text. Closest existing test:
//! `refresh_cookie.rs`, which finds the functions of the API that write the cookie; it cannot be extended, because this rule reads the
//! requests of the admin and holds them to two lists.

use headla_arch::cookie_paths::{faults, NO_COOKIE};
use headla_arch::source_scan::rust_sources;

#[test]
fn every_auth_path_of_the_admin_says_whether_it_touches_the_cookie() {
    let found = faults(&rust_sources(), NO_COOKIE);
    assert!(
        found.is_empty(),
        "a path whose answer sets or clears the refresh cookie belongs in COOKIE_PATHS (admin/src/api/cookie_turn.rs), any other in \
         NO_COOKIE (crates/arch/src/cookie_paths.rs): {found:#?}"
    );
    for (path, reason) in NO_COOKIE {
        assert!(!reason.trim().is_empty(), "{path} has no reason");
    }
}

#[test]
fn a_planted_path_in_neither_list_is_found() {
    let list = r#"/// "/auth/in-a-comment"
const COOKIE_PATHS: &[&str] = &["/auth/login", "/auth/both", "/auth/gone"];
const OTHER: &str = "/auth/not-in-the-list";
"#;
    let calls = r##"// "/auth/only-named" is a comment
async fn a() { attempt("POST", "/auth/login", None).await }
async fn b() { attempt("POST", "/auth/passkey", None).await }
async fn c(id: &str) {
    let path = format!("/auth/{id}/finish");
    helper(&path, r#"/auth/raw?x=1"#).await
}
async fn d() { read("/auth/sessions?return=count").await; read("/auth/both").await; read("/authors").await }
#[cfg(test)]
mod tests { fn t() { ask("/auth/of-a-test"); } }
"##;
    let at = |path: &str, text: &str| (path.to_string(), text.to_string());
    let sources = [
        at("admin/src/api/cookie_turn.rs", list),
        at("admin/src/features/auth/api/session.rs", calls),
        at("crates/api/src/auth/mod.rs", calls),
    ];
    let without = [
        ("/auth/sessions", "reads"),
        ("/auth/both", "reads"),
        ("/auth/old", "reads"),
    ];
    let file = "admin/src/features/auth/api/session.rs";
    assert_eq!(
        faults(&sources, &without),
        [
            format!("{file}:3 /auth/passkey is in neither list"),
            format!("{file}:5 /auth/{{id}}/finish is in neither list"),
            format!("{file}:6 /auth/raw is in neither list"),
            "/auth/both is in both lists".to_string(),
            "/auth/gone is listed and never used".to_string(),
            "/auth/old is listed and never used".to_string(),
        ]
    );
}
