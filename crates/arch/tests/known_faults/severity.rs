//! The issue of a fault names its severity in the words of SECURITY.md, which gives the days for the repair of each (issue #1586).
//!
//! The closest test is `a_known_fault_opens_one_issue_and_the_same_fault_opens_no_second_one`; it follows one fault through several runs
//! and cannot hold a list of vectors, and its file is near the size limit.

use super::{advisories, file, project, SMALLVEC};

/// The vector in `SMALLVEC`.
const VECTOR: &str = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H";

/// The severity line of the issue that a fault with this `cvss` value (as JSON) opens, for each of `values` in order.
fn severities(name: &str, values: &[String]) -> Vec<String> {
    let faults: Vec<String> = (values.iter().enumerate())
        .map(|(n, value)| {
            let fault = SMALLVEC.replace("RUSTSEC-2021-0003", &format!("RUSTSEC-2021-{n:04}"));
            fault.replace(&format!("\"{VECTOR}\""), value)
        })
        .collect();
    let dir = project(name, &[], &faults.join("\n"));
    let (code, said) = advisories(&dir, "check");
    assert_eq!(code, 1, "{said}");
    let (code, said) = advisories(&dir, "report");
    assert_eq!(code, 0, "{said}");
    let log = file(&dir, "log");
    log.lines()
        .filter_map(|line| line.strip_prefix("- Severity: ").map(String::from))
        .collect()
}

/// The scores are those of the CVSS v3.1 examples of FIRST and of its calculator; the words are those of its section 5, "Qualitative
/// Severity Rating Scale". The scores 4.0, 7.0 and 9.0 are the lowest of their words.
#[test]
fn the_severity_of_a_cvss_3_vector_is_a_word_of_the_security_policy() {
    let rated = [
        ("critical", "3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"), // 9.8
        ("critical", "3.1/AV:N/AC:L/PR:L/UI:N/S:C/C:H/I:H/A:H"), // 9.9
        ("critical", "3.0/AV:N/AC:H/PR:N/UI:N/S:C/C:H/I:H/A:H"), // 9.0
        ("high", "3.1/AV:N/AC:L/PR:L/UI:N/S:U/C:H/I:H/A:H"),     // 8.8
        ("high", "3.0/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:N/A:N"),     // 7.5
        ("high", "3.1/AV:L/AC:H/PR:L/UI:N/S:U/C:H/I:H/A:H"),     // 7.0
        ("medium", "3.1/AV:P/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"),   // 6.8
        ("medium", "3.1/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N"),   // 6.1
        ("medium", "3.1/AV:L/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:L"),   // 4.0
        ("low", "3.1/AV:L/AC:L/PR:L/UI:N/S:U/C:L/I:N/A:N"),      // 3.3
        ("low", "3.1/AV:N/AC:H/PR:N/UI:R/S:U/C:L/I:N/A:N"),      // 3.1
    ];
    let values: Vec<String> = rated.iter().map(|r| format!("\"CVSS:{}\"", r.1)).collect();
    let words: Vec<String> = rated
        .iter()
        .map(|(word, vector)| format!("{word} (CVSS:{vector})"))
        .collect();
    assert_eq!(severities("rated", &values), words);
    let policy = headla_arch::source_scan::root().join("SECURITY.md");
    let policy = std::fs::read_to_string(policy).unwrap_or_default();
    for (word, _) in rated {
        let row = format!("| {}{} |", word[..1].to_uppercase(), &word[1..]);
        assert!(policy.contains(&row), "SECURITY.md has no time for {word}");
    }
}

#[test]
fn a_severity_that_cannot_be_computed_is_left_to_the_maintainer() {
    let four = "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:H/VI:H/VA:H/SC:N/SI:N/SA:N";
    let no_impact = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:N";
    let half = "CVSS:3.1/AV:N/AC:L";
    let odd = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:X";
    let from =
        |vector| format!("the maintainer sets it (critical, high, medium or low) from {vector}");
    let none = "the maintainer sets it (critical, high, medium or low)";
    let mut values: Vec<String> = [four, no_impact, half, odd]
        .map(|vector| format!("\"{vector}\""))
        .into();
    // A text that is no vector is not repeated: outside a code block it could name somebody.
    values.extend(["null".into(), "\"@someone CVSS:3.1/AV:N\"".into()]);
    let lines = [
        from(four),
        from(no_impact),
        from(half),
        from(odd),
        none.into(),
        none.into(),
    ];
    assert_eq!(severities("unrated", &values), lines);
}
