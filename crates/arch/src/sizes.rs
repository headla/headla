//! Size rules: a source file has at most [`MAX_LINES`] lines, tests included, and starts with a `//!`
//! doc comment that says what the file is for.

/// The most lines a file may have.
pub const MAX_LINES: usize = 300;

/// Files over the limit, as `path <lines>` (the count is part of the entry, so a baselined file
/// cannot grow unnoticed).
pub fn too_long(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(_, text)| text.lines().count() > MAX_LINES)
        .map(|(path, text)| format!("{path} {}", text.lines().count()))
        .collect()
}

/// Files whose first non-empty line is not a `//!` comment.
pub fn without_inner_doc(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(_, text)| {
            !text
                .lines()
                .find(|l| !l.trim().is_empty())
                .is_some_and(|l| l.trim_start().starts_with("//!"))
        })
        .map(|(path, _)| path.clone())
        .collect()
}
