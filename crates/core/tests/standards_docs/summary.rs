//! The summary of `docs/asvs.md` counts its rows, and the page claims no more than the rows say.

use super::{read, rows};

/// The chapters of ASVS 5.0.0 and how many requirements each has, counted in the official CSV of the release.
const CHAPTERS: [(u8, usize); 17] = [
    (1, 30),
    (2, 13),
    (3, 31),
    (4, 16),
    (5, 13),
    (6, 47),
    (7, 19),
    (8, 13),
    (9, 7),
    (10, 36),
    (11, 24),
    (12, 12),
    (13, 21),
    (14, 13),
    (15, 21),
    (16, 17),
    (17, 12),
];

/// The five numbers of a summary line: requirements, met, partly met, not met, not applicable.
fn summary_line(asvs: &str, start: &str) -> Vec<usize> {
    let line = asvs.lines().find(|l| l.starts_with(start)).unwrap_or("");
    line.split('|')
        .skip(2)
        .filter_map(|c| c.trim().replace('*', "").parse().ok())
        .collect()
}

/// Issue #8: every requirement of every chapter is judged, and each line of the summary counts its own rows.
#[test]
fn the_asvs_summary_adds_up() {
    let asvs = read("docs/asvs.md");
    let all = rows(&asvs);
    let counted = |of: &str| -> Vec<usize> {
        let mine: Vec<_> = all.iter().filter(|r| r.0.starts_with(of)).collect();
        let of_status = |s: &str| mine.iter().filter(|r| r.2 == s).count();
        vec![
            mine.len(),
            of_status("met"),
            of_status("partly met"),
            of_status("not met"),
            of_status("not applicable"),
        ]
    };
    for (chapter, requirements) in CHAPTERS {
        let rows = counted(&format!("V{chapter}."));
        assert_eq!(rows[0], requirements, "the rows of chapter V{chapter}");
        let line = summary_line(&asvs, &format!("| V{chapter} "));
        assert_eq!(line, rows, "the summary of chapter V{chapter}");
    }
    assert_eq!(summary_line(&asvs, "| **All**"), counted("V"));
}

/// Issue #1533: the page says what the judgement is, and never claims more.
#[test]
fn the_page_says_judged_and_never_that_headla_conforms() {
    let page = read("docs/asvs.md");
    let words = page.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains("judged against ASVS 5.0 level 2, open rows listed"));
    let lower = words.to_lowercase();
    for claim in [
        "conforms",
        "conformant",
        "compliant",
        "complies",
        "certified",
    ] {
        assert!(!lower.contains(claim), "docs/asvs.md says \"{claim}\"");
    }
}
