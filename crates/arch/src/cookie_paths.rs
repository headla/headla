//! Which `/auth/` paths of the admin set or clear the refresh cookie (issue #1230). The admin sends the ones that do one at a time
//! (`COOKIE_PATHS` in `admin/src/api/cookie_turn.rs`); each other one is in [`NO_COOKIE`] with the reason why its answer never touches the
//! cookie. A path in neither list could run beside a renewal and sign the person out, so the rule reads every path the admin's code
//! writes, whatever the method: a call that hides its method in a helper is found too.

use crate::comments::rust_strings;
use crate::gated_code::{production, scanned, test_only};
use std::collections::BTreeSet;

/// The file that holds the admin's list, and the name of the list.
const LIST: (&str, &str) = ("admin/src/api/cookie_turn.rs", "COOKIE_PATHS");

/// The `/auth/` paths of the admin whose answer never sets or clears the refresh cookie, with the reason.
pub const NO_COOKIE: &[(&str, &str)] = &[
    ("/auth/methods", "only reads the sign-in methods"),
    (
        "/auth/sessions",
        "reads the sessions, or ends all of them; the sign-out that follows clears the cookie",
    ),
    (
        "/auth/sessions/{id}",
        "ends a session on the server and leaves the cookie",
    ),
    ("/auth/2fa", "only reads the state of two-factor sign-in"),
    (
        "/auth/2fa/setup",
        "makes a secret that counts only once it is confirmed",
    ),
    (
        "/auth/password/forgot",
        "sends a message to someone who is not signed in",
    ),
    (
        "/auth/password/set",
        "works with the secret of an emailed link and signs nobody in",
    ),
    (
        "/auth/password/add",
        "adds a password and keeps the session as it is",
    ),
    ("/auth/email/change", "sends a link and changes nothing yet"),
    (
        "/auth/email/confirm",
        "works with the secret of an emailed link and signs nobody in",
    ),
    (
        "/auth/{id}/start",
        "sets only the cookie of the provider's flow",
    ),
    ("/auth/identities", "only reads the ways a person signs in"),
    (
        "/auth/identities/link",
        "sets only the cookie of the provider's flow",
    ),
    (
        "/auth/identities/fresh",
        "sets only the cookie of the provider's flow",
    ),
    (
        "/auth/identities/{id}/unlink",
        "removes a provider and keeps the session as it is",
    ),
    (
        "/auth/providers",
        "only reads the settings of the providers",
    ),
    ("/auth/providers/{id}", "saves the settings of a provider"),
];

/// The `/auth/` path a string literal of the code holds, without its query.
fn auth_path(literal: &str) -> Option<&str> {
    let text = literal.trim_matches(|c| matches!(c, 'b' | 'r' | '#' | '"'));
    let path = text.split('?').next()?;
    path.starts_with("/auth/").then_some(path)
}

/// The paths of the admin's own list in `sources`.
fn cookie_paths(sources: &[(String, String)]) -> BTreeSet<&str> {
    let file = sources.iter().find(|(path, _)| path == LIST.0);
    let list = file.and_then(|(_, text)| text.split_once(&format!("const {}:", LIST.1)));
    let entries = list.and_then(|(_, rest)| rest.split_once("];"));
    let strings = entries.map(|(list, _)| rust_strings(list));
    strings
        .into_iter()
        .flatten()
        .filter_map(|(_, s)| auth_path(s))
        .collect()
}

/// What is wrong with the two lists: a path the admin's code writes that is in neither (`path:line`), a path that is in both, and an entry
/// no code writes any more.
pub fn faults(sources: &[(String, String)], no_cookie: &[(&str, &str)]) -> Vec<String> {
    let cookie = cookie_paths(sources);
    let without: BTreeSet<&str> = no_cookie.iter().map(|(path, _)| *path).collect();
    let tests = test_only(sources);
    let (mut found, mut written) = (vec![], BTreeSet::new());
    for (file, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with("admin/src/") && scanned(p, &tests, &[LIST.0]))
    {
        let code = production(text);
        for (line, path) in rust_strings(&code)
            .into_iter()
            .filter_map(|(line, s)| Some((line, auth_path(s)?)))
        {
            if !cookie.contains(path) && !without.contains(path) {
                found.push(format!("{file}:{line} {path} is in neither list"));
            }
            written.insert(path.to_string());
        }
    }
    found.extend(
        cookie
            .intersection(&without)
            .map(|p| format!("{p} is in both lists")),
    );
    let listed = cookie.union(&without);
    let stale = listed.filter(|p| !written.contains(**p));
    found.extend(stale.map(|p| format!("{p} is listed and never used")));
    found
}
