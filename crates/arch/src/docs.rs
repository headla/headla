//! Read the lists in the documents that describe the structure, so a test can hold them against each
//! other: the domain table, the crate table and the standalone-crate table of `ARCHITECTURE.md`, the domain
//! line of the builder prompt, the table of connections. `cryptography.rs` reads the tables of its page with the same functions.

use std::collections::BTreeSet;

/// The lines of the `### heading` section of a Markdown text (up to the next heading).
fn section<'a>(text: &'a str, heading: &str) -> Vec<&'a str> {
    let mut lines = text
        .lines()
        .skip_while(|l| l.trim() != format!("### {heading}"));
    lines.next();
    lines.take_while(|l| !l.starts_with('#')).collect()
}

/// The cells of a table row: `| a | b |` gives `["a", "b"]`.
pub(crate) fn cells(line: &str) -> Vec<&str> {
    let line = line.trim();
    if !line.starts_with('|') {
        return vec![];
    }
    line.trim_matches('|').split('|').map(str::trim).collect()
}

/// Every `` `name` `` in a text.
pub fn ticks(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The domains of the "Domains" table of ARCHITECTURE.md.
pub fn domains_of_architecture(text: &str) -> BTreeSet<String> {
    section(text, "Domains")
        .into_iter()
        .filter_map(|l| cells(l).first().map(|c| ticks(c)))
        .flatten()
        .collect()
}

/// The rows of the table of one `### heading` section, each as its cells (the row of headings and the one of dashes too).
pub(crate) fn rows<'a>(text: &'a str, heading: &str) -> Vec<Vec<&'a str>> {
    let rows = section(text, heading).into_iter().map(cells);
    rows.filter(|cells| !cells.is_empty()).collect()
}

/// The names in the first column of the table of one `### heading` section.
pub(crate) fn first_column(text: &str, heading: &str) -> BTreeSet<String> {
    rows(text, heading)
        .iter()
        .filter_map(|cells| cells.first())
        .flat_map(|cell| ticks(cell))
        .collect()
}

/// The crates of the first column of the "Crates" table of ARCHITECTURE.md.
pub fn crates_of_architecture(text: &str) -> BTreeSet<String> {
    first_column(text, "Crates")
}

/// The crates of the "Standalone crates" table of ARCHITECTURE.md (issue #285); the planned ones named in the
/// text below the table are not crates yet and do not count.
pub fn standalone_of_architecture(text: &str) -> BTreeSet<String> {
    first_column(text, "Standalone crates")
}

/// The variables of the "Environment variables" table of docs/install.md (issue #1380).
pub fn variables_of_install(text: &str) -> BTreeSet<String> {
    first_column(text, "Environment variables")
}

/// The rows of the "Every connection" table of docs/connections.md (issue #1508), without its heading and the line of dashes: the cells
/// of each row.
pub fn connections_of_guide(text: &str) -> Vec<Vec<&str>> {
    section(text, "Every connection")
        .into_iter()
        .map(cells)
        .filter(|row| !row.is_empty())
        .skip(2)
        .collect()
}

/// The domains named after `Domains:` in the builder prompt (they run to the first full stop).
pub fn domains_of_prompt(text: &str) -> BTreeSet<String> {
    let Some((_, rest)) = text.split_once("Domains:") else {
        return BTreeSet::new();
    };
    let list = rest.split('.').next().unwrap_or_default();
    list.split(',')
        .map(|d| d.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|d| !d.is_empty())
        .collect()
}
