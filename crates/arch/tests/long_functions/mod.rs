//! The one reader of function length for the tests that hold test files to 50 lines (`merge_gate_paths.rs`,
//! `superuser.rs`): it finds the top-level functions, sync and async, that run to 50 lines or more.

#![allow(dead_code)]

/// The name of the top-level function that `line` declares (`fn` or `async fn`), if it declares one.
fn declared(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("async fn ")
        .or_else(|| line.strip_prefix("fn "))?;
    rest.split('(').next()
}

/// The test functions of `text` that run to 50 lines or more: (name, lines).
pub fn long_tests(text: &str) -> Vec<(String, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut long = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(name) = declared(line) else {
            continue;
        };
        let length = lines[i..]
            .iter()
            .position(|l| *l == "}")
            .map_or(0, |end| end + 1);
        if length >= 50 {
            long.push((name.to_string(), length));
        }
    }
    long
}
