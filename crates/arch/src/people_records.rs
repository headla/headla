//! A full record of a person leaves only through the people service (issue #1142). `UserService` takes out of a person what the caller may
//! not read, so another service that reads the people's repository itself would hand out the hidden fields by accident:
//!
//! * the repository's `get` and `list` are called only in `crates/services/src/users/`;
//! * [`ACCOUNT_OF`], which gives the whole account to the rules that prove who someone is, is called only by the files of [`MAY_READ`];
//! * `UserService::find`, which checks nothing, and the repository's `by_email` are called only by the people service and by sign-in, which
//!   looks up the address a person types (issue #1356);
//! * a controller answers with `UserService::seen`, `get` or `list_by`, never with `find`.
//!
//! Test code is known by what declares it (`crate::gated_code`).

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};

/// The services, and the folder of the one that owns the people.
const SERVICES: &str = "crates/services/src/";
const PEOPLE: &str = "crates/services/src/users/";
/// The controllers.
const CONTROLLERS: &str = "crates/api/src/";

/// The function that gives the whole account of a person.
pub const ACCOUNT_OF: &str = "account_of(";

/// Where [`ACCOUNT_OF`] may be called: sign-in, sessions and second factors, which compare hashes and versions.
pub const MAY_READ: [&str; 2] = [SIGN_IN, "crates/services/src/access/two_factor.rs"];

/// The calls that read a full record from the repository, written without white space.
const READS: [&str; 4] = [
    "users.get(",
    "users.list(",
    "UserRepository::get(",
    "UserRepository::list(",
];

/// The folder of sign-in.
const SIGN_IN: &str = "crates/services/src/auth/";

/// The calls that read a person without a check from the people service.
const UNCHECKED: [&str; 2] = ["users.find(", "UserService::find("];

/// The calls that read the whole account of an address from the repository.
const BY_ADDRESS: [&str; 2] = ["users.by_email(", "UserRepository::by_email("];

/// The code of `text` that ships, on one line without white space, so a call broken over lines reads as one.
fn flat(text: &str) -> String {
    let code = without_rust_comments(&production(text));
    code.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Is `call` in `code`, and not only as the end of a longer name (`all_users.get(`)?
fn calls(code: &str, call: &str) -> bool {
    code.match_indices(call).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// The calls the file `path` may not make.
fn refused(path: &str) -> Vec<&'static str> {
    if path.starts_with(CONTROLLERS) {
        return UNCHECKED.to_vec();
    }
    if !path.starts_with(SERVICES) || path.starts_with(PEOPLE) {
        return vec![];
    }
    let mut refused = READS.to_vec();
    if !MAY_READ.iter().any(|allowed| path.starts_with(allowed)) {
        refused.push(ACCOUNT_OF);
    }
    if !path.starts_with(SIGN_IN) {
        refused.extend(UNCHECKED);
        refused.extend(BY_ADDRESS);
    }
    refused
}

/// The files of `sources` that read a full record of a person where they may not: `path calls <what>`, in the order of the files.
pub fn offenders(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources.iter().filter(|(p, _)| scanned(p, &tests, &[])) {
        let refused = refused(path);
        if refused.is_empty() {
            continue;
        }
        let code = flat(text);
        let made = refused.into_iter().filter(|call| calls(&code, call));
        found.extend(made.map(|call| format!("{path} calls {call})")));
    }
    found
}

/// The files of `sources` that call [`ACCOUNT_OF`], so the rule is seen to read the real ones.
pub fn account_readers(sources: &[(String, String)]) -> Vec<&str> {
    let tests = test_only(sources);
    sources
        .iter()
        .filter(|(p, t)| scanned(p, &tests, &[]) && calls(&flat(t), ACCOUNT_OF))
        .map(|(p, _)| p.as_str())
        .collect()
}
