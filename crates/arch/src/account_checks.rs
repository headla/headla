//! Only an administrator changes the account of an administrator (issue #1093): every service function that asks for the
//! `headla:users` right to update or delete calls `check_account` (`crates/services/src/users/membership.rs`) itself.
//! One that changes what a person signs in with also calls `check_sign_in` (issue #1114); the others are listed in [`NO_WAY_IN`].
//!
//! A function that only reads people or makes new ones names the privilege `select` or `insert` right after the resource. Any other use
//! of the resource counts as a change, also one whose privilege is a variable or that keeps the name in a constant, so a new way to
//! ask for the right cannot pass unread. Test code is known by what declares it (`crate::gated_code`).

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};
use crate::session_version::rust_items;

/// The services, the only code that asks for a right.
const SERVICES: &str = "crates/services/src/";

/// The resource, as [`rust_items`] writes it (upper case).
const PEOPLE: &str = "\"HEADLA:USERS\"";

/// What follows the resource in a call that changes nobody.
const HARMLESS: [&str; 2] = [", \"SELECT\"", ", \"INSERT\""];

/// The functions that change people and give the caller no way into the account, so they need no right to the person's roles, with
/// the reason: (path, name, reason).
pub const NO_WAY_IN: &[(&str, &str, &str)] = &[
    (
        "crates/services/src/users/mod.rs",
        "delete",
        "nobody signs in as a removed person",
    ),
    (
        "crates/services/src/users/lock.rs",
        "unlock",
        "the password stays the person's own",
    ),
    (
        "crates/services/src/auth/sessions.rs",
        "allow",
        "ending a session signs nobody in",
    ),
];

/// A service function that asks for the right to change people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changer {
    /// `path:line name`.
    pub at: String,
    pub path: String,
    pub name: String,
    /// It calls `check_account`.
    pub checks: bool,
    /// It calls `check_sign_in`.
    pub checks_sign_in: bool,
}

/// Does the item ask for the right to change or remove people?
fn changes_people(text: &str) -> bool {
    text.split(PEOPLE)
        .skip(1)
        .any(|after| !HARMLESS.iter().any(|h| after.starts_with(h)))
}

/// The service functions of `sources` that ask for the right to change or remove people, in the order of the files.
pub fn changers(sources: &[(String, String)]) -> Vec<Changer> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with(SERVICES) && scanned(p, &tests, &[]))
    {
        for item in rust_items(&without_rust_comments(&production(text))) {
            if changes_people(&item.text) {
                found.push(Changer {
                    at: format!("{path}:{} {}", item.line, item.name),
                    checks: item.text.contains("CHECK_ACCOUNT("),
                    checks_sign_in: item.text.contains("CHECK_SIGN_IN("),
                    path: path.clone(),
                    name: item.name,
                });
            }
        }
    }
    found
}

/// Is `one` the function `path` `name` of [`NO_WAY_IN`]?
fn is(one: &Changer, (path, name, _): &(&str, &str, &str)) -> bool {
    one.path == *path && one.name == *name
}

/// The functions of `all` that neither check the right to what the person signs in with nor are listed in [`NO_WAY_IN`].
pub fn without_sign_in_check(all: &[Changer]) -> Vec<String> {
    all.iter()
        .filter(|c| !c.checks_sign_in && !NO_WAY_IN.iter().any(|listed| is(c, listed)))
        .map(|c| c.at.clone())
        .collect()
}

/// The entries of [`NO_WAY_IN`] that let nothing through any more: the function is gone, or it makes the check.
pub fn stale_no_way_in(all: &[Changer]) -> Vec<String> {
    NO_WAY_IN
        .iter()
        .filter(|listed| !all.iter().any(|c| is(c, listed) && !c.checks_sign_in))
        .map(|(path, name, _)| format!("{path} {name}"))
        .collect()
}
