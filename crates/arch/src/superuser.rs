//! Who writes the superuser flag of a role (issue #508). Only the built-in Administrator role is a superuser: its
//! definition (`Role::administrator` in `crates/core/src/access/role.rs`) and the transaction that stores it
//! (`crates/db/src/repositories/auth/setup.rs`) set the flag, and no other code path does. A read of the flag (a
//! filter, a sort, an answer that copies it) is not a write. Test code is known by what declares it
//! (`crate::gated_code`), never by a file's name, so a production file is always read to its end.

use crate::gated_code::{production, scanned, test_only};

/// The two files of the built-in role setup, where the flag may be written.
pub const ALLOWED: &[&str] = &[
    "crates/core/src/access/role.rs",
    "crates/db/src/repositories/auth/setup.rs",
];

const FLAG: &str = "is_superuser";

/// What a field of that name may be declared as, or set to, without making a role a superuser.
const NOT_A_WRITE: &[&str] = &["bool", "Option<bool>", "default", "false"];

/// The lines of `code` with their numbers, a line that ends in the flag's `:` or `=` joined with the next line that has
/// code, so a value rustfmt moved to the next line is read with its field.
fn joined(code: &str) -> Vec<(usize, String)> {
    let open = |l: &str| {
        let t = l.trim_end();
        t.contains(FLAG) && (t.ends_with(':') || t.ends_with('='))
    };
    let mut out = vec![];
    let mut waiting: Option<(usize, String)> = None;
    for (n, raw) in code.lines().enumerate() {
        let (start, line) = match waiting.take() {
            Some((start, line)) => (start, format!("{line} {}", raw.trim())),
            None => (n + 1, raw.to_string()),
        };
        if open(&line) {
            waiting = Some((start, line));
        } else {
            out.push((start, line));
        }
    }
    out.extend(waiting);
    out
}

/// A copy of the flag from a stored role (`role.is_superuser`, `r.role.is_superuser`): an answer that shows it. A copy
/// from anything else (`body.is_superuser`) could carry a request's value, so it counts as a write.
fn from_stored_role(value: &str) -> bool {
    value == "role.is_superuser" || value.ends_with(".role.is_superuser")
}

/// Is the field given the value after `:` here something other than a declaration, `false` or a stored role's flag?
fn given(value: &str) -> bool {
    let value = value.trim_start();
    let value = value.split([',', '}', ')']).next().unwrap_or("").trim();
    !(value.is_empty()
        || value.starts_with(':')
        || from_stored_role(value)
        || NOT_A_WRITE.contains(&value))
}

/// Is the flag here the field shorthand of a struct literal (`Role { is_superuser, .. }`), which takes a local of that
/// name? `before` is the line up to the name, `after` the rest after it.
fn shorthand(before: &str, after: &str) -> bool {
    let start = before.trim_end();
    let listed = start.ends_with('{') || start.ends_with(',');
    listed && before.contains('{') && (after.starts_with(',') || after.starts_with('}'))
}

/// Does this one line of code set the flag (SQL `SET`, a Rust assignment, an upsert, a field given a value, or the
/// field shorthand)?
fn line_writes(line: &str) -> bool {
    for (at, _) in line.match_indices(FLAG) {
        let (before, after) = (&line[..at], line[at + FLAG.len()..].trim_start());
        let compared = after.starts_with("==") || after.starts_with("=>");
        if after.starts_with('=') && !compared {
            return true;
        }
        if after.strip_prefix(':').is_some_and(given) || shorthand(before, after) {
            return true;
        }
    }
    line.contains("excluded.is_superuser")
}

/// Does a statement `INSERT INTO headla_roles (...)` name the flag among its columns?
fn inserts_flag(text: &str) -> bool {
    text.match_indices("INSERT INTO headla_roles")
        .any(|(at, _)| {
            let tail = &text[at..];
            let end = tail.find(')').unwrap_or(tail.len());
            tail[..end].contains(FLAG)
        })
}

/// Every place outside the built-in role setup that writes the superuser flag: `path:line writes the superuser flag`.
pub fn writers(files: &[(String, String)]) -> Vec<String> {
    let tests = test_only(files);
    let mut found = vec![];
    for (path, text) in files.iter().filter(|(p, _)| scanned(p, &tests, ALLOWED)) {
        let code = production(text);
        for (n, line) in joined(&code) {
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line_writes(&line) {
                found.push(format!("{path}:{n} writes the superuser flag"));
            }
        }
        if inserts_flag(&code) {
            found.push(format!("{path} inserts a role with the superuser flag"));
        }
    }
    found
}
