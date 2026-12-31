//! The guide to permissions as the tests of its recipes read it: its halves, its recipes and their requests; and what holds the text
//! itself to the tests, to the words of the admin and to the README.

use std::fs;

/// The tests of the recipes.
const TESTS: &str = include_str!("../permission_recipes.rs");

fn read(path: &str) -> String {
    let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The two halves of the page: the guide, and the recipes.
pub fn halves() -> (String, String) {
    let page = read("docs/permissions.md");
    let (guide, recipes) = page.split_once("\n## Recipes\n").expect("## Recipes");
    (guide.into(), recipes.into())
}

/// The parts of the recipes, each a title and its text: first the collection they share, then the recipes.
pub fn parts() -> Vec<(String, String)> {
    let recipes = halves().1;
    let parts = recipes.split("\n### ").skip(1);
    parts
        .filter_map(|p| p.split_once('\n'))
        .map(|(title, text)| (title.into(), text.into()))
        .collect()
}

/// Each recipe of the page and the test that carries it out. The page is for readers outside the project, so it names no test (issue #1627).
const RECIPES: [(&str, &str); 4] = [
    (
        "Authors edit only their own posts",
        "authors_edit_only_their_own_posts",
    ),
    (
        "The public reads only published items",
        "the_public_reads_only_published_items",
    ),
    (
        "The help desk changes names and not roles",
        "the_help_desk_changes_names_and_not_roles",
    ),
    (
        "A role that works from the office only",
        "a_role_works_from_the_office_only",
    ),
];

/// The text of the recipe that `test` carries out.
pub fn recipe(test: &str) -> String {
    let title = RECIPES.iter().find(|(_, t)| *t == test).map(|(t, _)| *t);
    let found = parts().into_iter().find(|(t, _)| Some(t.as_str()) == title);
    found.unwrap_or_else(|| panic!("no recipe for {test}")).1
}

/// The requests of `text`, in order: each `http` block has the method and the path, then the body.
pub fn requests(text: &str) -> Vec<(String, String, String)> {
    let blocks = text.split("```http\n").skip(1);
    blocks
        .map(|b| {
            let block = b.split("\n```").next().unwrap_or_default();
            let (line, body) = block.split_once('\n').unwrap_or((block, "null"));
            let (method, path) = line.split_once(' ').expect("a method and a path");
            (method.into(), path.into(), body.into())
        })
        .collect()
}

#[test]
fn every_recipe_has_a_test_that_exists() {
    let parts = parts();
    assert!(
        parts.len() >= 5,
        "the shared start and four recipes: {parts:?}"
    );
    for (title, text) in &parts[1..] {
        let test = RECIPES.iter().find(|(t, _)| t == title).map(|(_, t)| *t);
        let test = test.unwrap_or_else(|| panic!("\"{title}\" has no test"));
        assert!(
            TESTS.contains(&format!("async fn {test}()")),
            "\"{title}\": {test} does not exist"
        );
        assert!(
            text.contains("**In the admin**") && text.contains("**With the API**"),
            "\"{title}\" lacks a way"
        );
    }
}

/// The steps in the admin name the buttons and choices by their words: each word in `*italics*` is a text of the admin.
#[test]
fn the_steps_in_the_admin_use_the_words_of_the_admin() {
    let catalogues = read("admin/locales/en.ftl") + read("crates/core/locales/en.ftl").as_str();
    let texts: Vec<&str> = catalogues
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .map(|(_, text)| text)
        .collect();
    let mut checked = 0;
    for (title, text) in parts() {
        let (_, steps) = text.split_once("**In the admin**").unwrap_or_default();
        let steps = steps.split("**With the API**").next().unwrap_or_default();
        for word in steps.split('*').skip(1).step_by(2) {
            let word = word.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                texts.contains(&word.as_str()),
                "\"{title}\": the admin has no \"{word}\""
            );
            checked += 1;
        }
    }
    assert!(checked >= 20, "only {checked} words");
}

#[test]
fn the_readme_links_to_the_page() {
    assert!(read("README.md").contains("](docs/permissions.md)"));
}
