//! Who reads the headers in which a reverse proxy names the client (issue #1858). Anybody can send them, and a proxy passes on the ones
//! it does not write, so they are read in one place, which knows the listed proxies and the one header they write.

use crate::comments::{rust_strings, without_rust_comments};
use crate::gated_code::{production, scanned, test_only};

/// The one reader: `TrustedProxies::reported`.
pub const READER: &str = "crates/core/src/net/proxies.rs";

/// Is `literal`, a text of the code with its quotes, the name of a header in which a proxy names the client, its scheme or its host?
fn names_the_client(literal: &str) -> bool {
    let name = literal.split('"').nth(1).unwrap_or("");
    let name = name.to_ascii_lowercase();
    name == "forwarded" || name == "x-real-ip" || name.starts_with("x-forwarded-")
}

/// Does `line` use the constant `FORWARDED` of the `http` crate, under its full path or imported by any form of `use`?
fn names_the_constant(line: &str) -> bool {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|word| word == "FORWARDED")
}

/// `path:line` of every name of such a header in production code outside [`READER`]: as a text, or as the constant of the `http` crate.
pub fn read_elsewhere(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources {
        if !scanned(path, &tests, &[READER]) {
            continue;
        }
        let code = production(text);
        let texts = rust_strings(&code).into_iter();
        let mut lines: Vec<usize> = texts
            .filter(|(_, text)| names_the_client(text))
            .map(|(line, _)| line)
            .collect();
        let bare = without_rust_comments(&code);
        let constants = bare.lines().enumerate();
        lines.extend(
            constants
                .filter(|(_, line)| names_the_constant(line))
                .map(|(i, _)| i + 1),
        );
        lines.sort_unstable();
        found.extend(lines.iter().map(|line| format!("{path}:{line}")));
    }
    found
}
