//! The reviewed list of paths the duplication rule does not read (`crates/arch/duplication-excluded.txt`): test fixtures,
//! generated files and vendored files. Each line is a path (a file, or a folder ending in `/`) and `# ` with the reason; a line without a reason
//! is refused, so every entry was argued for. A file entry covers that file only and a folder entry what is inside it; any other
//! form (a folder without its `/`, a pattern, an absolute path, `..`) is refused.

use std::fs;

/// The file of the list.
pub fn path() -> std::path::PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("duplication-excluded.txt")
}

/// The entries of a list text as (path, reason); an entry without a reason is an error. Blank lines and lines that start
/// with `#` are comments.
pub fn parse(text: &str) -> Result<Vec<(String, String)>, String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (path, reason) = l.split_once('#').unwrap_or((l, ""));
            let (path, reason) = (path.trim(), reason.trim());
            if path.is_empty() || reason.is_empty() {
                Err(format!(
                    "duplication-excluded.txt: `{l}` needs a path and `# <reason>`"
                ))
            } else if !well_formed(path) {
                Err(format!(
                    "duplication-excluded.txt: `{path}` must be a file (`a/b.rs`) or a folder ending in `/` (`a/b/`)"
                ))
            } else {
                Ok((path.to_string(), reason.to_string()))
            }
        })
        .collect()
}

/// A relative path without patterns or `..`, that ends in `/` (a folder) or names a file with an extension.
fn well_formed(path: &str) -> bool {
    let plain = !path.starts_with('/')
        && !path.contains(['*', '?', '[', '\\', ' '])
        && path.split('/').all(|part| part != ".." && part != ".");
    let last = path.rsplit('/').next().unwrap_or_default();
    plain && (path.ends_with('/') || last.contains('.'))
}

/// Whether the entry covers `path`: the same file, or a file inside the folder the entry names.
pub fn covers(entry: &str, path: &str) -> bool {
    if entry.ends_with('/') {
        path.starts_with(entry)
    } else {
        path == entry
    }
}

/// The entries of the list file.
pub fn list() -> Result<Vec<(String, String)>, String> {
    let text = fs::read_to_string(path()).map_err(|e| format!("{}: {e}", path().display()))?;
    parse(&text)
}
