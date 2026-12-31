//! Which source text is test code, by what the code says rather than by a file's name: an item under `#[cfg(test)]` (only
//! that item, so production code after it is still read), and the files of a module declared under `#[cfg(test)]` (with
//! or without `#[path]`, and every file under that module's folder).

use std::collections::BTreeSet;

const GATE: &str = "#[cfg(test)]";

/// The end (exclusive) of the item whose attributes start at line `from`: the line that ends in `;` before any brace, or
/// the line where its braces close again. The attributes (`#[cfg(test)]` among them) belong to the item.
fn item_end(lines: &[&str], from: usize) -> usize {
    let mut depth = 0i64;
    let mut opened = false;
    for (n, line) in lines.iter().enumerate().skip(from) {
        let code = line.split("//").next().unwrap_or("");
        let trimmed = code.trim();
        if trimmed.starts_with("#[") && !opened {
            continue;
        }
        for c in code.chars() {
            match c {
                '{' => (depth, opened) = (depth + 1, true),
                '}' => depth -= 1,
                _ => {}
            }
        }
        if (opened && depth <= 0) || (!opened && trimmed.ends_with(';')) {
            return n + 1;
        }
    }
    lines.len()
}

/// `text` with every item under `#[cfg(test)]` blanked: the lines stay, empty, so line numbers still match the file. One
/// pass over the lines, so a wrong item end can blank too much or too little but never read a line twice.
pub fn production(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut blank_to = 0;
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    for (n, line) in lines.iter().enumerate() {
        if n >= blank_to && line.trim() == GATE {
            // The gate line is an attribute of the item, so the item ends after it.
            blank_to = item_end(&lines, n);
        }
        out.push(if n < blank_to { "" } else { *line });
    }
    out.join("\n")
}

/// The folder of `path` (with its `/`), and the folder a module declared in it lives in.
fn folders(path: &str) -> (String, String) {
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    let dir = format!("{dir}/");
    let file = path.rsplit('/').next().unwrap_or("");
    let own = matches!(file, "mod.rs" | "lib.rs" | "main.rs");
    let children = if own {
        dir.clone()
    } else {
        format!("{}/", path.trim_end_matches(".rs"))
    };
    (dir, children)
}

/// The modules declared under `#[cfg(test)]` in `text`: (the `#[path]` given, or none; the module's name).
fn gated_modules(text: &str) -> Vec<(Option<String>, String)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut found = vec![];
    for (n, _) in lines.iter().enumerate().filter(|(_, l)| **l == GATE) {
        let mut given = None;
        // From the gate line, which is an attribute and so is passed over like the others.
        for line in &lines[n..] {
            if let Some(rest) = line.strip_prefix("#[path = \"") {
                given = rest.split('"').next().map(String::from);
            } else if line.starts_with("#[") {
                continue;
            } else {
                let name = line.strip_prefix("pub ").unwrap_or(line);
                if let Some(name) = name.strip_prefix("mod ").and_then(|m| m.strip_suffix(';')) {
                    found.push((given.clone(), name.trim().to_string()));
                }
                break;
            }
        }
    }
    found
}

/// The files and folders (ending in `/`) that only tests compile, from the `#[cfg(test)]` module declarations of `files`.
pub fn test_only(files: &[(String, String)]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (path, text) in files {
        let (dir, children) = folders(path);
        for (given, name) in gated_modules(text) {
            match given {
                Some(file) => {
                    out.insert(format!("{dir}{file}"));
                    if file.ends_with("/mod.rs") || file == "mod.rs" {
                        let (inner, _) = folders(&format!("{dir}{file}"));
                        out.insert(inner);
                    }
                }
                None => {
                    out.insert(format!("{children}{name}.rs"));
                    out.insert(format!("{children}{name}/"));
                }
            }
        }
    }
    out
}

/// Is `path` one of the test-only files or under one of the test-only folders?
pub fn is_test_only(path: &str, test_only: &BTreeSet<String>) -> bool {
    test_only
        .iter()
        .any(|t| path == t || (t.ends_with('/') && path.starts_with(t.as_str())))
}

/// Is `path` production code a rule reads: not an integration test (a crate's `tests/` folder), not one of the test-only files of
/// `tests`, not the architecture rules themselves (`crates/arch/`) and not one of the `allowed` files of the rule.
pub fn scanned(path: &str, tests: &BTreeSet<String>, allowed: &[&str]) -> bool {
    let integration = path.split('/').take(3).any(|part| part == "tests");
    !(integration
        || is_test_only(path, tests)
        || path.starts_with("crates/arch/")
        || allowed.contains(&path))
}
