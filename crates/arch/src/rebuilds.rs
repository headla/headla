//! Issues #1844 and #1872: the services ask for a rebuild of the database policies, and tell the instances of new permissions, in one place
//! only, the task that also makes the save ([`HELPER`]). What is asked for in the request itself is left out when the client goes away
//! right after the save, and a right that was taken away stays in force. For the same reason the services of the roles never clear the
//! cache themselves, and a function that saves the roles or the status of a person gives the save to that task (issue #1917).

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};
use crate::icon_buttons::scan::after_matching;
use crate::session_version::{holds, rust_items};

/// The folder the rule reads.
const SERVICES: &str = "crates/services/src/";

/// The services of the roles, grants and access policies: all they save is about who may do what.
const ACCESS: &str = "crates/services/src/access/";

/// The one place that saves a change and makes the policies again or tells the instances.
pub const HELPER: &str = "crates/services/src/shared/saved.rs";

/// `Services::sync_policies`, the rebuild at every start: no request asks for it, and it follows no change.
pub const START: &str = "crates/services/src/lib.rs";

const REBUILD: &str = "sync_policies(";
const TELL: &str = "policies_changed(";

/// The calls that only [`HELPER`] makes, of those a file at `path` could make.
fn refused(path: &str) -> Vec<&'static str> {
    let mut calls = vec![TELL, "policies_written("];
    if path != START {
        calls.push(REBUILD);
    }
    if path.starts_with(ACCESS) {
        calls.push(".written(");
    }
    calls
}

/// `path:line` of every [`refused`] call in the services outside [`HELPER`], and [`HELPER`] itself when it does not rebuild or does not tell
/// (a moved helper must not pass by going unread). Test code and comments are not read.
pub fn rebuilds_outside_the_helper(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    let mut missing = vec![REBUILD, TELL];
    for (path, text) in sources {
        if !path.starts_with(SERVICES) || !scanned(path, &tests, &[]) {
            continue;
        }
        for (i, line) in without_rust_comments(&production(text)).lines().enumerate() {
            let calls = |call: &str| line.contains(call) && !line.contains(&format!("fn {call}"));
            if path == HELPER {
                missing.retain(|call| !calls(call));
            } else if refused(path).into_iter().any(calls) {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found.extend(missing.iter().map(|call| format!("{HELPER}: no {call})")));
    found
}

/// The calls that save the roles or the status of a person at once.
const SAVES: [&str; 4] = [
    "users.insert(",
    "users.delete(",
    "setup.complete(",
    "setup.administrator(",
];

/// What makes a change of the roles or the status that another function may save: a value, and the field of it that counts, if only one does.
const CHANGES: [(&str, Option<&str>); 3] = [
    ("RoleChange {", None),
    ("PersonChange {", Some("status")),
    ("PersonChange {", Some("accepts_invite")),
];

/// The calls of [`HELPER`] that take the save.
const TASKS: [&str; 2] = ["save_permissions(", "save_with_policies("];

/// Does the text of an item (in upper case, with single spaces) have `call`, also with its receiver on a line of its own?
fn has(text: &str, call: &str) -> bool {
    text.replace(" .", ".").contains(&call.to_uppercase())
}

/// Does the text of an item make `value`, with the field `field` if one is given?
fn makes(text: &str, (value, field): (&str, Option<&str>)) -> bool {
    let value = value.to_uppercase();
    text.match_indices(&value).any(|(at, _)| {
        let open = at + value.len() - 1;
        let mut parts = text[open..after_matching(text, open)].split(['{', '}', ',']);
        field.is_none_or(|field| {
            let named =
                |part: &str| part.split(':').next().map(str::trim) == Some(&field.to_uppercase());
            parts.any(named)
        })
    })
}

fn in_a_task(text: &str) -> bool {
    TASKS.iter().any(|call| has(text, call))
}

/// `path:line function` of every function of the services that saves the roles or the status of a person and does not give the save to the
/// task of [`HELPER`] (issue #1917). A function that only makes the change passes when every function of its file that uses it does. A kind of
/// save that is found nowhere is named too: a renamed one must not pass by going unread. Test code and comments are not read.
pub fn people_saved_in_the_request(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    let (mut calls, mut changes) = (SAVES.to_vec(), CHANGES.to_vec());
    for (path, text) in sources {
        if !path.starts_with(SERVICES) || !scanned(path, &tests, &[]) {
            continue;
        }
        let items = rust_items(&without_rust_comments(&production(text)));
        for item in &items {
            let text = item.text.as_str();
            let saves = SAVES.iter().any(|call| has(text, call));
            let changed = CHANGES.iter().any(|change| makes(text, *change));
            if (saves && !in_a_task(text)) || (changed && !holds(item, &items, in_a_task)) {
                found.push(format!("{path}:{} {}", item.line, item.name));
            }
            calls.retain(|call| !has(text, call));
            changes.retain(|change| !makes(text, *change));
        }
    }
    found.extend(calls.iter().map(|call| format!("no save with `{call}`")));
    let gone = changes.iter().map(|(value, field)| {
        let field = field.map(|f| format!(" {f}")).unwrap_or_default();
        format!("no change with `{value}{field}`")
    });
    found.extend(gone);
    found
}
