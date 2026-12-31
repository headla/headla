//! Index definitions rule (issue #1263): the SQL of the production code asks for `pg_get_indexdef` of an index only inside the `THEN` of a `CASE`
//! that has first checked the index is one of ours (schema, table and name). PostgreSQL orders the conditions joined with `AND` as
//! it likes, so a call beside them can open an index of another schema that is dropped at that moment and fail with
//! "could not open relation with OID". A call inside the `THEN` of a `CASE WHEN` is only made for the rows the condition lets through.

use crate::gated_code::{production, scanned, test_only};

/// The call the rule looks for.
const CALL: &str = "pg_get_indexdef(";

/// The words of `text` (letters, digits and `_`), in upper case.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_uppercase)
}

/// Is the call, at the end of `before` (the text from the start of the item up to the call), inside the `THEN` of the innermost open
/// `CASE`? Each open `CASE` remembers its last `WHEN`, `THEN` or `ELSE`; a call in a `WHEN` condition is not guarded.
fn inside_case(before: &str) -> bool {
    let mut stack: Vec<bool> = Vec::new();
    for word in words(before) {
        match word.as_str() {
            "CASE" => stack.push(false),
            "WHEN" | "ELSE" => {
                if let Some(top) = stack.last_mut() {
                    *top = false;
                }
            }
            "THEN" => {
                if let Some(top) = stack.last_mut() {
                    *top = true;
                }
            }
            "END" => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.last().copied().unwrap_or(false)
}

/// The text of `code` without its comment lines, with the lines kept so numbers still match the file.
fn without_comments(code: &str) -> String {
    code.lines()
        .map(|l| {
            if l.trim_start().starts_with("//") {
                ""
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `path:line` of every call of `pg_get_indexdef` in production code that is not inside a `CASE`. An item starts at the last line
/// that begins a `const`, `static`, `fn` or `let` (after its leading spaces) before the call, so the `CASE` must be in the same item.
/// Every call of a line is checked.
pub fn unguarded_calls(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources.iter().filter(|(p, _)| scanned(p, &tests, &[])) {
        let code = without_comments(&production(text));
        let lines: Vec<&str> = code.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            let start = (0..=n).rev().find(|&i| begins_item(lines[i])).unwrap_or(0);
            let head = lines[start..n].join("\n");
            let open = line.match_indices(CALL).any(|(at, _)| {
                let before = format!("{head}\n{}", &line[..at]);
                !inside_case(&before)
            });
            if open {
                found.push(format!("{path}:{}", n + 1));
            }
        }
    }
    found
}

/// Does `line` begin an item or a statement the SQL text belongs to?
fn begins_item(line: &str) -> bool {
    let t = line.trim_start();
    let t = t
        .strip_prefix("pub(crate) ")
        .or(t.strip_prefix("pub "))
        .unwrap_or(t);
    ["const ", "static ", "fn ", "async fn ", "let "]
        .iter()
        .any(|k| t.starts_with(k))
}
