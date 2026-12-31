//! `docs/reference/access-rules.md` lists every filter operator and every rule variable with its label and one example, written from
//! the two registries (issue #1262), and the documents a reader comes from link to it (issue #1811). That the page is up to date is held
//! with the other reference pages, by `the_reference_pages_are_what_the_registries_say` in `registries.rs`.

use headla_arch::source_scan::root;
use headla_core::items::{operators, variables};
use std::fs;

const PATH: &str = "docs/reference/access-rules.md";

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The text of `page` under the line `heading`, up to the next heading of level two or three.
fn under<'a>(page: &'a str, heading: &str) -> Option<&'a str> {
    let (_, rest) = page.split_once(&format!("\n{heading}\n"))?;
    let end = ["\n## ", "\n### "]
        .iter()
        .filter_map(|next| rest.find(next))
        .min();
    Some(&rest[..end.unwrap_or(rest.len())])
}

// The closest test is `the_reference_pages_are_what_the_registries_say`; it compares whole pages and cannot say which entry is missing.
#[test]
fn every_operator_and_every_variable_is_on_the_page() {
    let page = read(PATH);
    let operators = operators::shared().all().iter().map(|o| {
        let meta = o.meta();
        (o.id(), meta.label, meta.example, meta.value.about())
    });
    let variables = variables::shared()
        .all()
        .iter()
        .map(|v| (v.id(), v.label(), v.example(), ""));
    for (id, label, example, value) in operators.chain(variables) {
        let section =
            under(&page, &format!("### `{id}`")).unwrap_or_else(|| panic!("{id} has no heading"));
        let first = format!("\n**{label}**. {value}");
        assert!(section.starts_with(&first), "{id}: {section}");
        assert!(section.contains(example), "the example of {id} is missing");
    }
    assert!(
        page.contains("(../permissions.md#rules-for-rows)"),
        "no link to the rules of rows"
    );
    assert!(
        page.contains("(../guide.md#access-control)"),
        "no link to the section of the guide on access control"
    );
}

// The closest test is `the_texts_point_at_each_other_and_the_prompt_carries_the_rules` in `docs_agree.rs`; it is about the texts that say
// where code goes, and looks in whole files, not in the section a reader of the rules comes from.
#[test]
fn the_documents_about_rules_and_filters_link_to_the_page() {
    for (path, heading, link) in [
        (
            "docs/permissions.md",
            "## Rules for rows",
            "(reference/access-rules.md)",
        ),
        (
            "docs/queries.md",
            "## Filters",
            "(reference/access-rules.md)",
        ),
        (
            "docs/guide.md",
            "## Access control",
            "(reference/access-rules.md)",
        ),
    ] {
        let text = read(path);
        let section = under(&text, heading).unwrap_or_default();
        assert!(section.contains(link), "{path}, {heading}: no {link}");
    }
    let architecture = read("ARCHITECTURE.md");
    for registry in ["| filter operators |", "| rule variables |"] {
        let row = architecture.lines().find(|line| line.starts_with(registry));
        assert!(
            row.is_some_and(|row| row.contains(&format!("`{PATH}`"))),
            "ARCHITECTURE.md: {registry} does not name the page as its recorded copy"
        );
    }
}
