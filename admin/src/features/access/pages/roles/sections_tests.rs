//! Tests of the sections of the privileges table (issue #360). The closest existing test is
//! `app::shell::nav::nav_tests::the_role_matrix_lists_its_system_rows_in_the_order_of_the_navigation`, which checks the rows against the
//! entries of the navigation; it does not check the headings, and `sections` is new, so these tests are new too.

use super::*;

fn collections() -> Vec<(String, String)> {
    vec![
        ("articles".into(), "Articles".into()),
        ("files".into(), "Files".into()),
    ]
}

#[test]
fn content_comes_first_with_the_collections_in_the_order_given_and_files_has_a_section_of_its_own()
{
    // Issue #1895: Files stands under a heading of its own after Content, as in the sidebar, wherever the list has it.
    let row = |id: &str, title: &str| (id.to_string(), title.to_string());
    let (articles, files, pages) = (
        row("articles", "Articles"),
        row("files", "Files"),
        row("pages", "Pages"),
    );
    let all = sections(&[articles.clone(), files.clone(), pages.clone()]);
    assert_eq!(all[0].heading, "common-content");
    assert_eq!(all[0].rows, [articles, pages]);
    assert_eq!(all[1].heading, "sidebar-group-files");
    assert_eq!(all[1].rows, [files]);
}

#[test]
fn the_groups_follow_in_the_order_of_the_navigation_under_the_headings_of_the_navigation() {
    let all = sections(&collections());
    let shown: Vec<(&str, Vec<&str>)> = all[1..]
        .iter()
        .map(|s| (s.heading, s.rows.iter().map(|r| r.0.as_str()).collect()))
        .collect();
    assert_eq!(
        shown,
        [
            ("sidebar-group-files", vec!["files"]),
            (
                "sidebar-group-manage",
                vec!["headla:users", "headla:activity"]
            ),
            (
                "settings-hub-group-data",
                vec!["headla:schema", "headla:roles"]
            ),
            (
                "settings-hub-group-developers",
                vec!["headla:tokens", "headla:webhooks"]
            ),
            ("settings-hub-group-project", vec!["headla:settings"]),
            ("settings-hub-system", vec!["headla:jobs"]),
        ]
    );
}

#[test]
fn every_area_is_in_exactly_one_section() {
    let all = sections(&collections());
    let areas: usize = all[2..].iter().map(|s| s.rows.len()).sum();
    assert_eq!(areas, resources::all().len());
}

#[test]
fn a_section_without_rows_is_not_there() {
    let all = sections(&[]);
    assert!(all.iter().all(|s| !s.rows.is_empty()));
    assert_eq!(all.len(), 5);
}
