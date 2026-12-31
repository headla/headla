//! No step of the self-test renews the browser's session from a live page of the admin (issues #1230 and #1298). The server takes each
//! refresh token once, so a renewal a step sends can run beside one of the admin and end the session. One file may send it, from a page
//! where the admin does not run ([`ALLOWED`]).
//!
//! Every other mention of the path in the code of `crates/check` must be one of two uses that send nothing from the browser: `hold`, which
//! keeps back the admin's own renewal, and a `Request` of the self-test's HTTP client, which holds no cookie.

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};

/// The file that leaves the admin before it renews the session.
pub const ALLOWED: &str = "crates/check/src/steps/auth/outside_admin.rs";

/// The path that renews a session.
const PATH: &str = "/auth/refresh";

/// What stands before the path, without white space, where it is not sent from the browser.
const HARMLESS: [&str; 2] = [".hold(\"", "Request::new(\"POST\",\""];

/// The places of `sources` (`path:line`) where the self-test may renew the session from a page of the admin.
pub fn faults(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (file, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with("crates/check/") && scanned(p, &tests, &[ALLOWED]))
    {
        let code = without_rust_comments(&production(text));
        for (at, _) in code.match_indices(PATH) {
            let before: String = code[..at].split_whitespace().collect();
            if !HARMLESS.iter().any(|use_| before.ends_with(use_)) {
                found.push(format!("{file}:{}", code[..at].lines().count()));
            }
        }
    }
    found
}
