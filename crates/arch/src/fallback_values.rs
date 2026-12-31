//! Issue #1246: a test never replaces a failed call by the value it then expects. In test code, `unwrap_or_else(|_| name.clone())`
//! hands the test the very value it compares with when the call fails, so the test compares a value with itself and cannot fail.
//! A test says `expect("why the call works")` instead.

use crate::gated_code::{is_test_only, production, test_only};

/// What starts the fallback; the rule then reads the text up to the end of the call.
const CALL: &str = "unwrap_or_else(|_|";

/// The lines of `text` that are test code: all of them in a test-only file, else those under `#[cfg(test)]`.
fn test_lines(text: &str, whole_file: bool) -> Vec<(usize, String)> {
    let prod = production(text);
    let prod: Vec<&str> = prod.lines().collect();
    text.lines()
        .enumerate()
        .filter(|(n, line)| whole_file || prod.get(*n).copied() != Some(*line))
        .map(|(n, line)| (n + 1, line.to_string()))
        .collect()
}

/// The lines (`path:line`) of `text` in `path` that fall back to the expected value; `whole` says every line is test code.
fn in_file(path: &str, text: &str, whole: bool) -> Vec<String> {
    // The code without spaces (so a call split over lines is one), and the line of each of its bytes, as `match_indices` counts them.
    let (mut flat, mut at) = (String::new(), Vec::new());
    for (n, line) in test_lines(text, whole) {
        for c in line.chars().filter(|c| !c.is_whitespace()) {
            flat.push(c);
            at.extend(std::iter::repeat_n(n, c.len_utf8()));
        }
    }
    let named = |rest: &str| {
        rest.split_once(".clone())")
            .map(|(name, _)| name)
            .is_some_and(|n| {
                !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || "_.".contains(c))
            })
    };
    flat.match_indices(CALL)
        .filter(|(start, _)| named(&flat[start + CALL.len()..]))
        .map(|(start, _)| format!("{path}:{}", at[start]))
        .collect()
}

/// `path:line` of every `unwrap_or_else(|_| <name>.clone())` in test code of `sources`. A file of a crate's `tests/` folder or `*_tests.rs`
/// is test code as a whole; so is a file only a `#[cfg(test)]` module declaration compiles. The rules of `crates/arch/` plant the text.
pub fn fallbacks_to_the_expected_value(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    sources
        .iter()
        .filter(|(p, _)| !p.starts_with("crates/arch/"))
        .flat_map(|(path, text)| {
            let whole = path.split('/').take(3).any(|part| part == "tests")
                || path.ends_with("_tests.rs")
                || is_test_only(path, &tests);
            in_file(path, text, whole)
        })
        .collect()
}
