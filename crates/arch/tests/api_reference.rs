//! The API reference in `docs/reference/api*.md` is what the OpenAPI document and the examples say (issue #1383). After a change to
//! the API or to an example run `cargo test -p headla-arch --test api_reference -- --ignored bless`.
//!
//! The closest test is `the_reference_pages_are_what_the_registries_say` in `registries.rs`; it is not extended, because these pages
//! come from the document and its examples and not from a registry, and that file is close to its 300 lines.

use headla_arch::api_reference::{pages, problems, read_examples, Page};
use headla_arch::source_scan::root;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;

/// The OpenAPI document of the code, and the examples.
fn sources() -> (Value, Value) {
    let text = fs::read_to_string(root().join("crates/api/tests/openapi.golden.json")).unwrap();
    let examples = read_examples(&root().join("crates/arch/api-examples"));
    (
        serde_json::from_str(&text).unwrap(),
        examples.unwrap_or_else(|e| panic!("{e}")),
    )
}

fn written(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The checked-in pages of the parts (the index is `api.md`).
fn part_pages() -> Vec<Page> {
    let (doc, examples) = sources();
    let all = pages(&doc, &examples).into_iter().skip(1);
    all.map(|p| Page {
        text: written(&p.path),
        path: p.path,
    })
    .collect()
}

#[test]
fn the_reference_pages_are_what_the_document_says() {
    let (doc, examples) = sources();
    let all = pages(&doc, &examples);
    assert_eq!(all.len(), 8, "the index and seven parts");
    for page in all {
        assert!(
            written(&page.path) == page.text,
            "{} is out of date: run cargo test -p headla-arch --test api_reference -- --ignored bless",
            page.path
        );
    }
}

#[test]
fn every_route_of_the_document_has_one_section_with_an_example() {
    let (doc, examples) = sources();
    assert_eq!(problems(&doc, &examples), Vec::<String>::new());
    let pages = part_pages();
    let index = written("docs/reference/api.md");
    let mut count = 0;
    for (path, item) in doc["paths"].as_object().unwrap() {
        for method in item.as_object().unwrap().keys() {
            let key = format!("{} {path}", method.to_uppercase());
            let heading = format!("### `{key}`\n");
            let sections: Vec<&str> = pages
                .iter()
                .flat_map(|p| p.text.split(heading.as_str()).skip(1))
                .collect();
            assert_eq!(sections.len(), 1, "sections of {key}");
            let own = sections[0].split("\n### ").next().unwrap_or_default();
            let example = own.split("**Example**").nth(1).unwrap_or_default();
            assert!(example.contains("```sh\ncurl "), "{key} has no example");
            let sent =
                method == "get" || example.contains(&format!("-X {}", method.to_uppercase()));
            assert!(sent, "the example of {key} sends another method");
            assert!(
                index.contains(&format!("* [`{key}`](")),
                "{key} is not in the index"
            );
            count += 1;
        }
    }
    assert!(count >= 138, "only {count} routes");
}

/// The anchors of the headings of a page, as they are made where Markdown is shown.
fn anchors(text: &str) -> Vec<String> {
    let headings = text.lines().filter(|l| l.starts_with('#'));
    headings
        .map(|l| {
            let title = l.trim_start_matches('#').trim().to_lowercase();
            title
                .replace(' ', "-")
                .replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "")
        })
        .collect()
}

#[test]
fn every_link_of_the_reference_and_the_page_on_queries_leads_somewhere() {
    let mut paths: Vec<String> = part_pages().into_iter().map(|p| p.path).collect();
    paths.extend(["docs/reference/api.md", "docs/queries.md"].map(String::from));
    let mut broken = BTreeSet::new();
    for path in &paths {
        let text = written(path);
        let own = anchors(&text);
        assert!(own.len() > 3, "{path} has no headings");
        let distinct: BTreeSet<&String> = own.iter().collect();
        assert_eq!(own.len(), distinct.len(), "{path} has two equal headings");
        for link in text.split("](").skip(1) {
            let link = link.split(')').next().unwrap_or_default();
            let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
            let folder = root().join(path);
            let target = match file {
                "" => root().join(path),
                _ => folder.parent().unwrap().join(file),
            };
            let there = fs::read_to_string(target).map(|t| anchors(&t));
            let found = there.is_ok_and(|a| anchor.is_empty() || a.iter().any(|x| x == anchor));
            if !found {
                broken.insert(format!("{path}: {link}"));
            }
        }
    }
    assert_eq!(broken, BTreeSet::new());
}

#[test]
fn the_readme_leads_to_the_reference() {
    let readme = written("README.md");
    for page in ["docs/reference/api.md", "docs/queries.md"] {
        assert!(readme.contains(&format!("]({page})")), "no link to {page}");
    }
}

/// Write the pages. Run on purpose after a change to the API or to an example.
#[test]
#[ignore = "writes docs/reference/api*.md; run it on purpose after a change to the API or an example"]
fn bless() {
    let (doc, examples) = sources();
    for page in pages(&doc, &examples) {
        assert!(fs::write(root().join(&page.path), page.text).is_ok());
    }
}
