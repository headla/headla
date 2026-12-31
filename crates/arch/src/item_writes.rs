//! Item writes (issue #1172): the column check of a write is called only inside `crates/access`, by `checked_write`, which also fills in
//! the presets of the caller's grants. A write path that called the check itself would skip the presets.

/// The function that checks the columns of a write.
const CHECK: &str = "check_write_columns";

/// `path:line` of every line outside `crates/access/` (and this crate, which names the word) that names the column check.
pub fn column_checks_outside_access(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in sources {
        if path.starts_with("crates/access/") || path.starts_with("crates/arch/") {
            continue;
        }
        let lines = text.lines().enumerate();
        let named = lines.filter(|(_, line)| line.contains(CHECK));
        found.extend(named.map(|(i, _)| format!("{path}:{}", i + 1)));
    }
    found
}
