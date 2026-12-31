//! Test layout rule: tests live in `*_tests.rs` files next to the code, in an inline `mod tests`, or
//! in a crate's `tests/` folder. A file of `src/` that has "test" in its name but does not end in
//! `_tests.rs` (`tests.rs`, `tests_values.rs`, `test_support.rs`) breaks the naming. The word is
//! matched whole, so `contest.rs` is fine.

/// Files of `src/` folders with a misnamed test file name.
pub fn misnamed(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .map(|(path, _)| path)
        .filter(|path| path.contains("/src/"))
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or_default();
            let stem = name.trim_end_matches(".rs");
            stem.split('_').any(|w| w == "test" || w == "tests") && !stem.ends_with("_tests")
        })
        .cloned()
        .collect()
}
