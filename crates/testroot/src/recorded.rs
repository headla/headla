//! The recorded copies of a test's output (issue #533): a test writes what it makes today, line by line, and holds it to the
//! copy kept next to it in `tests/`, so a change shows as the first line that differs. The `bless` test of each such file
//! writes the copy anew when a change is meant.

use std::path::Path;

/// Compares `now` with the recorded copy `golden`: the copy has at least `min_lines` lines (so a missing file fails), and
/// every line is the same. The error names the first line that differs, or the two line counts.
pub fn compare(golden: &str, now: &str, min_lines: usize) -> Result<(), String> {
    if golden.lines().count() < min_lines {
        return Err(format!(
            "the recorded file is missing: fewer than {min_lines} lines"
        ));
    }
    for (n, (a, b)) in golden.lines().zip(now.lines()).enumerate() {
        if a != b {
            return Err(format!("line {}: recorded {a:?}, now {b:?}", n + 1));
        }
    }
    let (was, is) = (golden.lines().count(), now.lines().count());
    if was == is {
        Ok(())
    } else {
        Err(format!("{was} lines recorded, {is} now"))
    }
}

/// Holds `now` to the recorded copy at `path` (see [`compare`]); a test fails with the first difference.
pub fn assert_same(path: &Path, now: &str, min_lines: usize) {
    let golden = std::fs::read_to_string(path).unwrap_or_default();
    if let Err(e) = compare(&golden, now, min_lines) {
        panic!("{}: {e}", path.display());
    }
}

/// Writes `now` as the recorded copy at `path` (the ignored `bless` test of a recorded file).
pub fn bless(path: &Path, now: &str) {
    if let Err(e) = std::fs::write(path, now) {
        panic!("{}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_lines_pass_and_the_first_line_that_differs_is_named() {
        assert_eq!(compare("a\nb\nc\n", "a\nb\nc\n", 3), Ok(()));
        let err = compare("a\nb\nc\n", "a\nx\nc\n", 3).unwrap_err();
        assert!(err.starts_with("line 2:") && err.contains("\"x\""), "{err}");
    }

    #[test]
    fn a_missing_copy_and_a_line_more_or_less_fail() {
        let missing = compare("", "a\n", 1).unwrap_err();
        assert!(missing.contains("missing"), "{missing}");
        assert!(compare("a\nb\n", "a\nb\n", 3).is_err(), "too few lines");
        assert_eq!(
            compare("a\nb\n", "a\nb\nc\n", 2),
            Err("2 lines recorded, 3 now".into())
        );
        assert_eq!(
            compare("a\nb\nc\n", "a\nb\n", 2),
            Err("3 lines recorded, 2 now".into())
        );
    }
}
