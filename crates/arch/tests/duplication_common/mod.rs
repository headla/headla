//! What the tests of the duplication rule share (`duplication.rs`, `duplication_baseline.rs` and `duplication_finder.rs`):
//! a block long enough to be a copy, planted files, and the baseline text of what was found.

use headla_arch::duplication::{entries, total_lines, Duplicate};

/// About 70 tokens over 10 lines: enough to be a copy.
pub const BLOCK: &str = "fn render(rows: &[Row], width: usize) -> String {
    let mut out = String::new();
    for row in rows.iter().filter(|r| r.visible) {
        let label = row.label.trim();
        let pad = width.saturating_sub(label.len());
        out.push_str(&format!(\"{label}{}\", \" \".repeat(pad)));
        out.push(';');
    }
    out
}
";

pub fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

pub fn found(files: &[(String, String)]) -> Vec<Duplicate> {
    headla_arch::duplication::find(files).unwrap_or_else(|e| panic!("{e}"))
}

/// The text `git merge-file --union` makes of a merge base and two sides, as the `merge=union` attribute of the baseline
/// does on a real merge (issue #898). `tag` names the folder, so tests running at once do not share files.
#[allow(dead_code)] // only `duplication_baseline.rs` merges baselines
pub fn union_merge(tag: &str, base: &str, ours: &str, theirs: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("union-{tag}"));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        path
    };
    let sides = [
        write("ours", ours),
        write("base", base),
        write("theirs", theirs),
    ];
    let out = std::process::Command::new("git")
        .args(["merge-file", "--union", "-p"])
        .args(&sides)
        .output()
        .unwrap_or_else(|e| panic!("git is needed: {e}"));
    // git exits with the number of conflicts it met (each resolved by keeping both sides) and with a negative code on error.
    assert!(
        matches!(out.status.code(), Some(0..=127)),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The baseline text of `found`: its entries and its total.
#[allow(dead_code)] // only `duplication_baseline.rs` writes a baseline; `duplication.rs` reads the real one
pub fn baseline_of(found: &[Duplicate]) -> String {
    format!(
        "{}\ntotal: {} lines\n",
        entries(found).join("\n"),
        total_lines(found)
    )
}
