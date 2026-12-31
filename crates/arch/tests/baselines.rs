//! The baseline mechanism: a new offender fails, a stale entry fails, a met rule needs no file, and
//! the lists in `baselines/` are sorted, so a change shows as one line.

use headla_arch::baseline::{compare, parse, path};
use std::fs;

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_offenders_of_the_baseline_pass() {
    let text = "# today's offenders\n\na.rs\nb.rs\n";
    assert_eq!(compare("rule", text, &list(&["b.rs", "a.rs"])), Ok(()));
}

#[test]
fn a_new_offender_fails() {
    let err = compare("rule", "a.rs\n", &list(&["a.rs", "c.rs"])).unwrap_err();
    assert!(
        err.contains("new offenders") && err.contains("c.rs"),
        "{err}"
    );
    assert!(!err.contains("stale"), "{err}");
}

#[test]
fn a_stale_entry_fails() {
    let err = compare("rule", "a.rs\nb.rs\n", &list(&["a.rs"])).unwrap_err();
    assert!(
        err.contains("stale entries") && err.contains("b.rs"),
        "{err}"
    );
    assert!(err.contains("baselines/rule.txt"), "{err}");
    // Each stale line is named on its own, with what to do (issue #825).
    let err = compare("rule", "a.rs\nb.rs\nc.rs\n", &list(&["a.rs"])).unwrap_err();
    for line in ["b.rs", "c.rs"] {
        let said = format!("stale baseline entry: {line}; remove it");
        assert!(err.contains(&said), "{err}");
    }
}

// A new test, named in issue #843: the closest is `a_stale_entry_fails`, but a line listed twice still offends, so it is
// not stale, and that test's cases must keep passing the duplicate check.
#[test]
fn a_line_listed_twice_fails_even_when_it_still_offends() {
    // A union merge can keep the same line twice in different places (issue #843).
    let err = compare("rule", "a.rs\nb.rs\na.rs\n", &list(&["a.rs", "b.rs"])).unwrap_err();
    assert!(
        err.contains("duplicate baseline entry: a.rs; remove it"),
        "{err}"
    );
    assert!(
        !err.contains("b.rs"),
        "only the repeated line is named: {err}"
    );
    assert!(
        !err.contains("stale") && !err.contains("new offenders"),
        "{err}"
    );
    // Blank lines and comments may repeat; only entries count.
    let text = "# one\n\na.rs\n# one\n\nb.rs\n";
    assert_eq!(compare("rule", text, &list(&["a.rs", "b.rs"])), Ok(()));
}

#[test]
fn a_met_rule_needs_no_baseline_file() {
    assert_eq!(compare("rule", "", &[]), Ok(()));
    assert!(compare("rule", "", &list(&["a.rs"])).is_err());
    assert_eq!(parse("# only a comment\n\n"), parse(""));
}

#[test]
fn every_baseline_file_is_sorted_and_has_no_duplicates() {
    let dir = path("x")
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    for entry in fs::read_dir(dir)
        .map(|d| d.flatten().collect::<Vec<_>>())
        .unwrap_or_default()
    {
        let text = fs::read_to_string(entry.path()).unwrap_or_default();
        let entries: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        let mut sorted = entries.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(entries, sorted, "{} is not sorted", entry.path().display());
    }
}
