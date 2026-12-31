//! The repair command of the duplication baseline (issues #842 and #898) run on a copy of the real baseline that a union
//! merge spoiled: it must write the real baseline back, and a second run must change nothing.
//!
//! A new test file: the closest is `duplication_baseline.rs`, which held this test until issue #898 grew that file past the
//! 300-line limit.

use std::path::Path;
use std::process::Output;

/// Run `fix-duplication-baseline` on `path`.
fn fix(path: &Path) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_fix-duplication-baseline"))
        .arg(path)
        .output()
        .unwrap_or_else(|e| panic!("{e}"))
}

/// The real baseline as a union merge leaves it: a stale line, a second (higher) total before the real one, and two
/// entries out of order. Lines are picked by what they hold, never by place (issue #898).
fn spoiled(real: &str) -> String {
    let total = real
        .lines()
        .find(|l| l.starts_with("total: "))
        .unwrap_or_else(|| panic!("{real}"));
    let mut lines: Vec<&str> = real.lines().filter(|l| *l != total).collect();
    lines.extend([
        "crates/x/src/gone.rs: block 00000000",
        "total: 99999 lines",
        total,
    ]);
    let is_entry =
        |l: &str| !l.trim().is_empty() && !l.starts_with('#') && !l.starts_with("total: ");
    let at: Vec<usize> = (0..lines.len()).filter(|&i| is_entry(lines[i])).collect();
    assert!(at.len() > 2, "{real}");
    // The layout rule of the repair's module docs: every comment of the baseline sits above its first entry.
    assert!(
        lines[at[0]..].iter().all(|l| !l.starts_with('#')),
        "a comment below the first entry would move to the top on repair"
    );
    lines.swap(at[0], at[at.len() - 2]);
    lines.join("\n") + "\n"
}

#[test]
fn the_repair_command_restores_the_real_baseline_after_a_union_merge() {
    let real = std::fs::read_to_string(headla_arch::baseline::path("duplication"))
        .unwrap_or_else(|e| panic!("{e}"));
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("duplication-842.txt");
    let text = spoiled(&real);
    assert_ne!(text, real);
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    let run = fix(&path);
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        real,
        "{said}"
    );
    assert!(said.trim_end().ends_with(": repaired"), "{said}");
    // A second run finds nothing to change and says so, leaving the file as it is.
    let again = fix(&path);
    let said = String::from_utf8_lossy(&again.stdout);
    assert!(again.status.success(), "{said}");
    assert!(said.trim_end().ends_with(": already right"), "{said}");
    assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), real);
}
