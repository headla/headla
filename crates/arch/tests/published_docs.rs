//! The pages of `docs/` that the website publishes are written for readers outside the project (issue #1627): they name no issue number
//! (the public repository starts with new ones, so an old number would point at another issue), no internal decision and no test as
//! evidence. Every row of a table stands in its table. The pages that are not published keep their references.

use headla_arch::source_scan::{files, root};
use std::sync::OnceLock;

/// The pages of `docs/` that the website does not publish.
const NOT_PUBLISHED: [&str; 6] = [
    "docs/asvs.md",
    "docs/builder-prompt.md",
    "docs/launch-protections.md",
    "docs/licences.md",
    "docs/lucide.md",
    "docs/standards.md",
];

/// What a published page may not say, in lower case and on one line.
const REFUSED: [&str; 4] = ["issue #", "decision of the owner", "`test:", "`step:"];

/// The names in backticks that look like the name of a test: six words or more, which no event, column
/// or function of the pages has. `text` is as written: the name of a variable (`HEADLA_FILES_S3_ACCESS_KEY_FILE`) is in capitals.
fn long_names(text: &str) -> impl Iterator<Item = &str> {
    let names = text.split('`').skip(1).step_by(2);
    names.filter(|n| {
        let plain = n
            .chars()
            .all(|c| c == '_' || c.is_ascii_lowercase() || c.is_ascii_digit());
        plain && n.split('_').count() >= 6
    })
}

/// The pages for contributors that may name the file of a test: the table of the gates in `docs/upgrades.md` says which file checks what.
const MAY_NAME_TEST_FILES: [&str; 1] = ["docs/upgrades.md"];

/// The names in backticks that are the path of a test file (`crates/<crate>/tests/<name>.rs`): a reader outside the project has no such file.
fn test_file_paths(flat: &str) -> impl Iterator<Item = &str> {
    let names = flat.split('`').skip(1).step_by(2);
    names.filter(|n| n.starts_with("crates/") && n.contains("/tests/") && n.ends_with(".rs"))
}

/// Stems of test files that are also names the pages use for a table, a column or a query parameter.
const NAMES_OF_THE_PRODUCT: [&str; 5] = [
    "access_policies",
    "api_tokens",
    "based_on",
    "max_limit",
    "two_factor",
];

/// The file stems of the test files (`crates/<crate>/tests/<stem>.rs`) that have an underscore. A stem of one word (`events`, `files`) is
/// an ordinary word that the pages use for other things.
fn test_stems() -> &'static [String] {
    static STEMS: OnceLock<Vec<String>> = OnceLock::new();
    STEMS.get_or_init(|| {
        let mut stems: Vec<String> = files("crates", &["rs"])
            .into_iter()
            .filter(|(path, _)| path.contains("/tests/") && path.matches('/').count() == 3)
            .filter_map(|(path, _)| {
                let name = path.rsplit('/').next()?.strip_suffix(".rs")?;
                (name.contains('_') && !NAMES_OF_THE_PRODUCT.contains(&name))
                    .then(|| name.to_string())
            })
            .collect();
        stems.sort();
        stems
    })
}

/// The names in backticks that are the short name of a test file, as `counter_keys` for `crates/api/tests/counter_keys.rs`.
fn test_file_stems(flat: &str) -> impl Iterator<Item = &str> {
    let names = flat.split('`').skip(1).step_by(2);
    names.filter(|n| test_stems().binary_search(&n.to_string()).is_ok())
}

/// Whether `text` has a `#` with the number of an issue behind it. A colour (`#445063`, `#1c4ca8`), a character reference (`&#39;`) and the
/// anchor of a numbered heading (`#5-the-server-secret`) are none.
fn names_an_issue(text: &str) -> bool {
    text.match_indices('#').any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = &text[at + 1..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let next = after.chars().nth(digits);
        let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
        (1..=5).contains(&digits)
            && before != Some('&')
            && next != Some('-')
            && !is_word(before)
            && !is_word(next)
    })
}

/// The numbers of the lines that look like a row of a table and belong to none: an empty line ends a table, and the website then shows
/// the rows after it as text with pipes. The first row of a table has the line of dashes under it.
fn rows_without_a_table(text: &str) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let is_row = |line: &str| line.starts_with('|');
    let is_dashes = |line: &str| is_row(line) && line.chars().all(|c| "|-: ".contains(c));
    let mut in_code = false;
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        in_code ^= line.starts_with("```");
        let starts = is_row(line)
            && !at
                .checked_sub(1)
                .is_some_and(|before| is_row(lines[before]));
        let has_dashes = lines.get(at + 1).is_some_and(|next| is_dashes(next));
        if starts && !in_code && !has_dashes {
            found.push(at + 1);
        }
    }
    found
}

/// What is wrong with one page: a line for each fault.
fn faults(page: &str, text: &str) -> Vec<String> {
    let numbered = text
        .lines()
        .enumerate()
        .filter(|(_, line)| names_an_issue(line));
    let mut found: Vec<String> = numbered
        .map(|(n, line)| format!("{page}:{} names an issue: {}", n + 1, line.trim()))
        .collect();
    let rows = rows_without_a_table(text).into_iter();
    found.extend(
        rows.map(|n| format!("{page}:{n} is a row of a table that an empty line has ended")),
    );
    // On one line, so that a line break inside the words hides nothing.
    let written = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let flat = written.to_lowercase();
    let refused = REFUSED.iter().filter(|words| flat.contains(*words));
    found.extend(refused.map(|words| format!("{page} says \"{words}\"")));
    found.extend(long_names(&written).map(|name| format!("{page} names a test: {name}")));
    if !MAY_NAME_TEST_FILES.contains(&page) {
        let paths = test_file_paths(&flat);
        found.extend(paths.map(|path| format!("{page} names a test file: {path}")));
        let stems = test_file_stems(&flat);
        found.extend(stems.map(|name| format!("{page} names a test file: {name}")));
    }
    found
}

/// Closest test: `no_text_speaks_of_a_migration_in_progress` in docs_agree.rs, which refuses words in three named texts of contributors;
/// this one reads every published page and has to tell an issue number from a colour and an anchor, so it cannot be extended.
#[test]
fn a_published_page_names_no_issue_no_decision_and_no_test_and_has_whole_tables() {
    let pages: Vec<(String, String)> = files("docs", &["md"])
        .into_iter()
        .filter(|(page, _)| !NOT_PUBLISHED.contains(&page.as_str()))
        .collect();
    assert!(pages.len() >= 40, "only {} pages were read", pages.len());
    let found: Vec<String> = pages
        .iter()
        .flat_map(|(page, text)| faults(page, text))
        .collect();
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// Closest test: the one above; it passes on clean pages, so it cannot show that a fault is found.
#[test]
fn a_planted_fault_is_found_and_a_colour_an_anchor_or_a_whole_table_is_none() {
    for planted in [
        "It is refused (issue #1488).",
        "It is refused (#573).",
        "Issues #20 and\n#21 are open.",
        "Issue #<number> says so.",
        "A Decision of\nthe owner.",
        "Refused (`test:a_name`).",
        "Shown (`step:badges`).",
        "Refused, as `a_part_of_an_object_is_refused` shows.",
        "Checked by `crates/api/tests/x.rs`.",
        "Checked by `counter_keys`.",
        "Checked by `crates/arch/tests/docs_agree.rs`, a long\nline.",
        "#7",
        "| A | B |\n|---|---|\n| a | b |\n\n| c | d |",
        "| c | d |",
    ] {
        assert!(!faults("page", planted).is_empty(), "not found: {planted}");
    }
    for clean in [
        "The ink is #445063 or #1c4ca8 on `#rrggbb`.",
        "See [the secret](#5-the-server-secret) and [install](install.md#3-the-settings).",
        "A quote is &#39; there.",
        "## 5. The secret",
        "The event `two_factor_key_not_opened` and the text `a part of an object is refused`.",
        "The `events` and `files` are words, `max_limit` is a parameter and `counter_keys_x` is no file.",
        "Set `HEADLA_FILES_S3_ACCESS_KEY_FILE` to a path.",
        "The owner decides, and the test email is sent.",
        "Text:\n\n| A | B |\n|:--|---|\n| a | b |\n| c | d |\n\nText.",
        "```sh\nheadla export\n| less\n```",
    ] {
        assert_eq!(faults("page", clean), Vec::<String>::new());
    }
}

/// Closest test: the one above, which plants faults on an ordinary page; the exception for contributor pages needs a page name.
#[test]
fn a_page_on_the_list_of_contributor_pages_may_name_a_test_file() {
    let text = "Checked by `crates/api/tests/x.rs`.";
    assert_eq!(faults("docs/upgrades.md", text), Vec::<String>::new());
    assert!(!faults("docs/other.md", text).is_empty());
}

/// Closest test: the first one; a page that was renamed or removed would leave a stale entry in the list without failing it.
#[test]
fn every_page_on_the_list_of_unpublished_pages_exists() {
    for page in NOT_PUBLISHED {
        assert!(root().join(page).is_file(), "{page} does not exist");
    }
}
