//! Every write that changes a person's roles or second factor raises their token version in the same function (issue
//! #747), so the sessions made before the change end with it: a path that misses the raise keeps old privileges alive.
//!
//! A write is SQL text that inserts, updates or deletes rows of `headla_user_roles`, or an `UPDATE headla_users` that sets
//! `totp_enabled`. Its function is the Rust item that holds the text (a `fn`, or a `const` with the statement) or, in a
//! migration, the statement or the `$$` body (a `DO` block, a function) around it. The write passes when:
//! - its item raises the version itself (`token_version = token_version + 1`, or `token_version = GREATEST(token_version,
//!   ...)`, the version the service raised, #573), calls the one raise of `crates/db/src/repositories/users/raise.rs`
//!   (`raise::raise`, `raise::raise_on`, or `raise::apply` with the raise its caller asks for, #741) or makes the person in
//!   the same item (`INSERT INTO headla_users`: a new person has no session yet);
//! - its item is a `const` or a helper `fn`, and every `fn` of the same file that uses it does one of those;
//! - it is listed in [`OWN_CHANGES`] with the reason.
//!
//! Test code is known by what declares it (`crate::gated_code`); integration tests and this crate are not read.

use crate::gated_code::{is_test_only, production, test_only};
use std::collections::BTreeSet;

/// Writes let through without a raise, with the reason: (path, item, reason). Empty since #781, when a person's own change of
/// their second factor began to raise their version too (the session that made it gets fresh tokens); an entry needs a reason
/// a maintainer accepts, and the arch test keeps it empty.
pub const OWN_CHANGES: &[(&str, &str, &str)] = &[];

/// What makes SQL text a write of a person's roles (compared in upper case, with the white space made single).
const ROLE_WRITES: &[&str] = &[
    "INSERT INTO HEADLA_USER_ROLES",
    "UPDATE HEADLA_USER_ROLES",
    "DELETE FROM HEADLA_USER_ROLES",
];

/// What raises the token version, or makes the person (who has no session yet).
const RAISES: &[&str] = &[
    "TOKEN_VERSION = TOKEN_VERSION + 1",
    "TOKEN_VERSION = GREATEST(TOKEN_VERSION",
    "RAISE::RAISE",
    "RAISE::APPLY(",
    "INSERT INTO HEADLA_USERS ",
    "INSERT INTO HEADLA_USERS(",
];

/// One item of a file: its name (`fn`, `const` or `static`, or `sql` in a migration), whether it is a `fn`, the line it
/// starts on, and its text without comments, in upper case with the white space made single.
#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub is_fn: bool,
    pub line: usize,
    pub text: String,
}

fn normal(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

/// Does the item write a person's roles or turn their second factor on or off?
pub fn writes(text: &str) -> bool {
    let factor = text.contains("UPDATE HEADLA_USERS SET") && text.contains("TOTP_ENABLED =");
    factor || ROLE_WRITES.iter().any(|w| text.contains(w))
}

fn raises(text: &str) -> bool {
    RAISES.iter().any(|r| text.contains(r))
}

/// The kind and name of the item a line starts (`fn`, `const`, `static`), with any `pub`, `pub(...)` and `async` before it.
fn starts_item(line: &str) -> Option<(bool, String)> {
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub(") {
        rest = after
            .split_once(')')
            .map(|(_, r)| r.trim_start())
            .unwrap_or("");
    }
    rest = rest.strip_prefix("pub ").unwrap_or(rest);
    rest = rest.strip_prefix("async ").unwrap_or(rest);
    let (is_fn, rest) = match rest.split_once(' ') {
        Some(("fn", r)) => (true, r),
        Some(("const" | "static", r)) => (false, r),
        _ => return None,
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some((is_fn, name))
}

/// The items of a Rust file, each running to the start of the next one. Comment lines are left out.
pub fn rust_items(code: &str) -> Vec<Item> {
    let mut items: Vec<Item> = vec![];
    let mut texts: Vec<String> = vec![];
    for (n, line) in code.lines().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        if let Some((is_fn, name)) = starts_item(line) {
            let (line, text) = (n + 1, String::new());
            items.push(Item {
                name,
                is_fn,
                line,
                text,
            });
            texts.push(String::new());
        }
        if let Some(last) = texts.last_mut() {
            last.push_str(line);
            last.push('\n');
        }
    }
    for (item, text) in items.iter_mut().zip(texts) {
        item.text = normal(&text);
    }
    items
}

/// The items of a migration: each `$$` body (a `DO` block, a function) and each statement between them. Comment lines
/// are left out.
pub fn sql_items(sql: &str) -> Vec<Item> {
    let mut items = vec![];
    let mut line = 1;
    for (n, part) in sql.split("$$").enumerate() {
        let pieces: Vec<&str> = if n % 2 == 1 {
            vec![part]
        } else {
            part.split(';').collect()
        };
        for piece in pieces {
            let code = |l: &&str| !l.trim().is_empty() && !l.trim_start().starts_with("--");
            let first = piece.lines().position(|l| code(&l)).unwrap_or(0);
            let lines: Vec<&str> = piece.lines().filter(code).collect();
            let (at, text) = (line + first, normal(&lines.join("\n")));
            items.push(Item {
                name: "sql".into(),
                is_fn: false,
                line: at,
                text,
            });
            line += piece.matches('\n').count();
        }
    }
    items
}

/// Does the text of another item name `name` as a whole word (a call of the `fn`, a use of the `const`)?
fn uses(text: &str, name: &str) -> bool {
    let name = name.to_uppercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(&name).any(|(at, _)| {
        !word(text[..at].chars().next_back()) && !word(text[at + name.len()..].chars().next())
    })
}

/// Does `item` do what `does` looks for in its text, or does every `fn` of its file (`all`) that uses it?
pub fn holds(item: &Item, all: &[Item], does: impl Fn(&str) -> bool) -> bool {
    if does(&item.text) {
        return true;
    }
    let users: Vec<&Item> = all
        .iter()
        .filter(|o| o.is_fn && o.line != item.line && uses(&o.text, &item.name))
        .collect();
    !users.is_empty() && users.iter().all(|o| does(&o.text))
}

/// Writes let through: (path, item, reason).
pub type OwnChanges<'a> = &'a [(&'a str, &'a str, &'a str)];

fn own_change(own: OwnChanges, path: &str, name: &str) -> bool {
    own.iter().any(|(p, n, _)| *p == path && *n == name)
}

/// Production Rust files of the crates (not integration tests, not test-only modules, not this crate) and migrations.
fn scanned(files: &[(String, String)]) -> Vec<(String, Vec<Item>)> {
    let tests = test_only(files);
    let mut out = vec![];
    for (path, text) in files {
        if path.ends_with(".sql") && path.starts_with("migrations/") {
            out.push((path.clone(), sql_items(text)));
            continue;
        }
        let integration = path.split('/').take(3).any(|part| part == "tests");
        let skip = integration || is_test_only(path, &tests) || path.starts_with("crates/arch/");
        if path.ends_with(".rs") && !skip {
            out.push((path.clone(), rust_items(&production(text))));
        }
    }
    out
}

/// Every write of a person's roles or second factor without a raise of their token version in its function:
/// `path:line name writes ...`.
pub fn unraised(files: &[(String, String)]) -> Vec<String> {
    unraised_besides(files, OWN_CHANGES)
}

/// [`unraised`] with `own` as the writes let through (the tests plant a list of their own).
pub fn unraised_besides(files: &[(String, String)], own: OwnChanges) -> Vec<String> {
    let mut found = vec![];
    for (path, items) in scanned(files) {
        for item in items.iter().filter(|i| writes(&i.text)) {
            if !holds(item, &items, raises) && !own_change(own, &path, &item.name) {
                let (line, name) = (item.line, &item.name);
                found.push(format!(
                    "{path}:{line} {name} writes a person's roles or second factor without raising their token version"
                ));
            }
        }
    }
    found
}

/// Entries of [`OWN_CHANGES`] that name no write any more: a list that only shrinks never keeps a stale entry.
pub fn stale_own_changes(files: &[(String, String)]) -> Vec<String> {
    stale_besides(files, OWN_CHANGES)
}

/// [`stale_own_changes`] of the list `own`.
pub fn stale_besides(files: &[(String, String)], own: OwnChanges) -> Vec<String> {
    let writers: BTreeSet<(String, String)> = scanned(files)
        .into_iter()
        .flat_map(|(path, items)| {
            items
                .into_iter()
                .filter(|i| writes(&i.text))
                .map(move |i| (path.clone(), i.name))
        })
        .collect();
    own.iter()
        .filter(|(p, n, _)| !writers.contains(&(p.to_string(), n.to_string())))
        .map(|(p, n, _)| format!("{p} {n}"))
        .collect()
}
