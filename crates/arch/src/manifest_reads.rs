//! The rule of issue #345: a test finds its crate folder when it runs, through `headla_testroot::manifest_dir`,
//! and reads `CARGO_MANIFEST_DIR` nowhere else. A build-time `env!` read or a lookup copied into a file of its own
//! lets two checkouts that share one target folder read each other's files (issue #344).

/// Files that may name the variable: the helper, the build helpers (Cargo gives them the value they build with),
/// and this rule with its tests, which name it in text.
const EXEMPT: &[&str] = &[
    "crates/testroot/",
    "crates/registry-build/",
    "/build.rs",
    "crates/arch/src/manifest_reads.rs",
    "crates/arch/tests/manifest_reads.rs",
];

fn exempt(path: &str) -> bool {
    EXEMPT.iter().any(|e| path.contains(e))
}

/// The one accepted read, whitespace removed: the helper handed the folder the test was built in. A trailing comma is
/// what rustfmt writes when the call spans lines. A local `fn manifest_dir` or a bare `from_running` does not match.
const HELPER_CALLS: &[&str] = &[
    "headla_testroot::manifest_dir(env!(\"CARGO_MANIFEST_DIR\"))",
    "headla_testroot::manifest_dir(env!(\"CARGO_MANIFEST_DIR\"),)",
];

const NAME: &str = "CARGO_MANIFEST_DIR";

/// The code of a file without whitespace or comment lines, and the line number of each byte kept.
fn compact(text: &str) -> (String, Vec<usize>) {
    let (mut code, mut line_of) = (String::new(), vec![]);
    for (at, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        for c in line.chars().filter(|c| !c.is_whitespace()) {
            code.push(c);
            line_of.extend(std::iter::repeat_n(at + 1, c.len_utf8()));
        }
    }
    (code, line_of)
}

/// The line numbers of one file that name the variable outside an accepted helper call.
fn stray_lines(text: &str) -> Vec<usize> {
    let (code, line_of) = compact(text);
    let calls: Vec<(usize, usize)> = HELPER_CALLS
        .iter()
        .flat_map(|call| code.match_indices(call).map(|(at, m)| (at, at + m.len())))
        .collect();
    let mut out: Vec<usize> = code
        .match_indices(NAME)
        .filter(|(at, _)| !calls.iter().any(|(from, to)| from <= at && at < to))
        .filter_map(|(at, _)| line_of.get(at).copied())
        .collect();
    out.dedup();
    out
}

/// `path:line` for every line that names `CARGO_MANIFEST_DIR` outside the helper call (comment lines do not count).
pub fn stray_reads(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(p, _)| !exempt(p))
        .flat_map(|(path, text)| {
            stray_lines(text)
                .into_iter()
                .map(move |line| format!("{path}:{line}"))
        })
        .collect()
}
