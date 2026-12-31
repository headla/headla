//! Issue #1234: a task of `spawn_forever` outlives the component that started it, and a write to a signal of a component that is
//! gone stops the whole admin. So inside such a task the features and components write a signal only with `set_if_alive`
//! ([`HELPER`]). Neither may the task lend what it reads of a signal to a request (`send(&name.peek()).await`): the signal stays
//! borrowed until the answer, and taking the component down or typing in the field meanwhile stops the admin too. It copies the
//! value first.

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};
use crate::icon_buttons::scan::after_matching;

/// The file of the one helper that writes a signal which may be gone.
pub const HELPER: &str = "admin/src/util/late.rs";

/// The folders the rule reads.
const FOLDERS: [&str; 2] = ["admin/src/features/", "admin/src/components/"];

/// What starts a task that outlives its component.
const TASK: &str = "spawn_forever(";

/// The calls that write a signal and panic when it is gone.
const WRITES: [&str; 4] = [".set(", ".write()", ".with_mut(", ".toggle()"];

/// The calls that borrow a signal.
const READS: [&str; 2] = [".peek()", ".read()"];

/// A signal of the state of the app, which lives as long as the app, so a late write always finds it.
#[derive(Debug)]
pub struct Living {
    pub path: &'static str,
    pub signal: &'static str,
    pub reason: &'static str,
}

/// The signals a task may write itself.
pub const LIVING: [Living; 1] = [Living {
    path: "admin/src/features/users/people.rs",
    signal: "KEPT",
    reason: "a global signal: the people read once for every picker and cell",
}];

/// The expression (names, dots, `*` and `&`) that ends at the end of `head`, also when the call after it is on a line of its own.
fn receiver(head: &str) -> &str {
    let head = head.trim_end();
    let start = head
        .rfind(|c: char| !(c.is_alphanumeric() || "_.*&".contains(c)))
        .map_or(0, |i| {
            i + head[i..].chars().next().map_or(1, char::len_utf8)
        });
    &head[start..]
}

/// Where in `task` a signal that is not `living` is written, or lent out as `&signal.peek()`.
fn offences(task: &str, living: &[&str]) -> Vec<usize> {
    let writes = WRITES.iter().flat_map(|call| task.match_indices(call));
    let written = writes
        .map(|(at, _)| at)
        .filter(|at| !living.contains(&receiver(&task[..*at]).trim_start_matches('*')));
    let reads = READS.iter().flat_map(|call| task.match_indices(call));
    let lent = reads
        .map(|(at, _)| at)
        .filter(|at| receiver(&task[..*at]).starts_with('&'));
    written.chain(lent).collect()
}

/// `path:line` of every direct write and every lent read of a signal inside a `spawn_forever` task of the features and the
/// components, but for the `living` signals. Test code and comments are not read. Sorted by line in each file.
pub fn late_writes(sources: &[(String, String)], living: &[Living]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources {
        if !FOLDERS.iter().any(|f| path.starts_with(f)) || !scanned(path, &tests, &[]) {
            continue;
        }
        let own: Vec<&str> = living
            .iter()
            .filter(|l| l.path == path)
            .map(|l| l.signal)
            .collect();
        let code = without_rust_comments(&production(text));
        let mut lines: Vec<usize> = Vec::new();
        for (at, _) in code.match_indices(TASK) {
            let open = at + TASK.len() - 1;
            let task = &code[open..after_matching(&code, open)];
            let line_of = |i: usize| code[..open + i].matches('\n').count() + 1;
            lines.extend(offences(task, &own).into_iter().map(line_of));
        }
        lines.sort_unstable();
        lines.dedup();
        found.extend(lines.iter().map(|line| format!("{path}:{line}")));
    }
    found
}
