//! Which messages type the number of a limit instead of taking it from the constant (issue #1768).

use super::{constants, is_limit_name};
use crate::comments::{rust_strings, without_rust_comments};
use crate::gated_code::{production, scanned, test_only};

/// The numbers that stand behind "most" in a text: `At most 2,048 characters` gives 2048.
fn most_of(text: &str) -> Vec<u64> {
    text.split("most ")
        .skip(1)
        .filter_map(|rest| {
            let word = rest.split_whitespace().next()?;
            let digits = word.trim_end_matches(|c: char| !c.is_ascii_digit());
            digits.replace(',', "").parse().ok()
        })
        .collect()
}

/// Does `code` use the name `name`, as a whole word?
fn uses(code: &str, name: &str) -> bool {
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|word| word == name)
}

/// `path:line: "text" types the number of NAME` for each text of `sources` that says "most" and the number of a limit that its file uses.
pub fn typed_limits(sources: &[(String, String)]) -> Vec<String> {
    let known = constants(sources);
    let limits: Vec<(&str, u64)> = known
        .iter()
        .filter_map(|(id, c)| Some((id.rsplit(':').next()?, c.value?)))
        .filter(|(name, _)| is_limit_name(name))
        .collect();
    let tests = test_only(sources);
    let mut found = vec![];
    for (path, text) in sources.iter().filter(|(p, _)| scanned(p, &tests, &[])) {
        let code = without_rust_comments(&production(text));
        for (line, said) in rust_strings(&code) {
            let typed = most_of(said);
            let limit = limits
                .iter()
                .find(|(name, value)| typed.contains(value) && uses(&code, name));
            if let Some((name, _)) = limit {
                let said = said.trim_matches('"');
                found.push(format!(
                    "{path}:{line}: \"{said}\" types the number of {name}"
                ));
            }
        }
    }
    found
}
