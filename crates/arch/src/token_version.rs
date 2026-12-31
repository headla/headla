//! Token version rule (issue #741): a raise of a person's token version is one SQL increment, made in the one file that raises
//! (`crates/db/src/repositories/users/raise.rs`), and the new value comes back from PostgreSQL. Code that works out a version
//! itself (`token_version += 1`, `old.token_version + 1`, `GREATEST(token_version, $7)`) writes the same version twice when two
//! raises overlap, so a session made between them keeps working; it is refused everywhere else. Test code is known by what
//! declares it (`crate::gated_code`), as in the superuser rule.

use crate::gated_code::{production, scanned, test_only};

/// The one file that raises a token version.
pub const RAISE_FILE: &str = "crates/db/src/repositories/users/raise.rs";

const NAME: &str = "token_version";

/// Does this line work out a token version: the name next to `+` or `-` (a sum, `+=`, `-=`), or inside `GREATEST`/`LEAST`?
fn computes(line: &str) -> bool {
    let sum = line.match_indices(NAME).any(|(at, _)| {
        let after = line[at + NAME.len()..].trim_start();
        let before = line[..at].trim_end();
        let before = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
        let before = before.trim_end();
        let next = after.starts_with('+') || (after.starts_with('-') && !after.starts_with("->"));
        next || before.ends_with('+') || before.ends_with('-')
    });
    sum || ["GREATEST(", "LEAST("]
        .iter()
        .any(|f| line.contains(&format!("{f}{NAME}")))
}

/// `path:line` of every place outside the raise that works out a token version, and the raise file when it is missing or
/// does not raise in SQL (a moved file must not pass the rule by going unread).
pub fn computed_versions(files: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    match files.iter().find(|(p, _)| p == RAISE_FILE) {
        Some((_, text)) if text.contains("SET token_version = token_version + 1") => {}
        _ => found.push(format!("{RAISE_FILE}: no SQL raise")),
    }
    let tests = test_only(files);
    for (path, text) in files
        .iter()
        .filter(|(p, _)| scanned(p, &tests, &[RAISE_FILE]))
    {
        for (n, line) in production(text).lines().enumerate() {
            if !line.trim_start().starts_with("//") && computes(line) {
                found.push(format!("{path}:{} works out a token version", n + 1));
            }
        }
    }
    found
}
