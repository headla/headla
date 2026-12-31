//! The structure of the sidebar: the folders of the collections, the order, and which headings are open.

use super::*;

fn coll(name: &str, group: &str, sort: i32) -> CollectionInfo {
    CollectionInfo {
        name: name.into(),
        group: group.into(),
        sort,
        ..CollectionInfo::default()
    }
}

fn names<'a>(f: &'a Folder) -> Vec<&'a str> {
    f.collections.iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn collections_on_their_own_come_first_and_each_group_name_is_a_folder() {
    let all = vec![
        coll("articles", "Writing", 1),
        coll("authors", "People", 2),
        coll("pages", "Writing", 3),
        coll("settings", "", 4),
    ];
    let folders = folders(&all);
    let seen: Vec<(Option<&str>, Vec<&str>)> = folders.iter().map(|f| (f.name, names(f))).collect();
    assert_eq!(
        seen,
        [
            (None, vec!["settings"]),
            (Some("Writing"), vec!["articles", "pages"]),
            (Some("People"), vec!["authors"]),
        ]
    );
}

#[test]
fn the_order_is_the_place_and_then_the_title_without_regard_to_case() {
    let all = vec![
        coll("zebra", "", 0),
        coll("apple", "", 0),
        coll("mango", "", 0),
        coll("first", "", -1),
        coll("last", "", 9),
    ];
    let order: Vec<String> = folders(&all)[0]
        .collections
        .iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(order, ["first", "apple", "mango", "zebra", "last"]);
    let mixed = vec![coll("b", "", 0), coll("a", "", 0)];
    let mut upper = coll("c", "", 0);
    upper.label = "Alpha".into();
    let all = [mixed, vec![upper]].concat();
    assert_eq!(
        names(&folders(&all)[0]),
        ["a", "c", "b"],
        "the title is what is sorted: the label of c makes it Alpha"
    );
}

#[test]
fn no_collections_are_no_folders_and_a_blank_group_is_no_folder() {
    assert!(folders(&[]).is_empty());
    let blank = vec![coll("a", "   ", 0)];
    let made = folders(&blank);
    assert_eq!((made.len(), made[0].name), (1, None));
    let only_named = vec![coll("a", "Writing", 0)];
    let made = folders(&only_named);
    assert_eq!(
        (made.len(), made[0].name),
        (1, Some("Writing")),
        "no empty folder of collections on their own"
    );
}

#[test]
fn a_heading_is_open_unless_it_was_closed_and_the_icons_have_no_headings() {
    let closed = vec!["system".to_string(), folder_id("Writing")];
    assert!(!is_open(&closed, "system", false));
    assert!(is_open(&closed, "people", false));
    assert!(!is_open(&closed, &folder_id("Writing"), false));
    assert!(
        is_open(&closed, "system", true),
        "icons only: everything is shown"
    );
}

#[test]
fn a_click_closes_an_open_heading_and_opens_a_closed_one() {
    let none: Vec<String> = vec![];
    let one = toggled(&none, "system");
    assert_eq!(one, ["system"]);
    assert_eq!(toggled(&one, "people"), ["system", "people"]);
    assert!(toggled(&one, "system").is_empty());
}

#[test]
fn going_to_a_page_opens_its_group_and_its_folder_and_leaves_the_others_closed() {
    let closed = vec![
        "system".to_string(),
        "people".to_string(),
        folder_id("Writing"),
    ];
    let here = vec!["system".to_string()];
    assert_eq!(opened_for(&closed, &here), ["people", "folder:Writing"]);
    assert_eq!(opened_for(&closed, &[]), closed);
}

#[test]
fn the_groups_of_the_hub_are_four_in_the_order_the_issue_gives_and_each_heading_says_what_its_pages_are(
) {
    // Changed with issue #360: every group has a heading that names what it holds (the review found "Settings" repeated the hub's name), so
    // Data and access (Data model, Roles & permissions) replaces the bare setup list and the groups are four, not five.
    let ids: Vec<&str> = GROUPS.iter().map(|g| g.id).collect();
    assert_eq!(ids, ["data", "developer", "project", "system"]);
    let headed: Vec<(&str, String)> = GROUPS
        .iter()
        .map(|g| (g.id, crate::i18n::text(g.heading, &[])))
        .collect();
    assert_eq!(
        headed,
        [
            ("data", "Data and access".to_string()),
            ("developer", "Developers".to_string()),
            ("project", "Project".to_string()),
            ("system", "System".to_string()),
        ]
    );
    assert_eq!(crate::i18n::text(MAIN_HEADING, &[]), "Manage");
    assert!(GROUPS.iter().all(|g| !g.id.contains(':')) && folder_id("data").contains(':'));
    assert!(GROUPS.iter().all(|g| g.id != CONTENT && g.id != MAIN));
}

#[test]
fn a_page_of_a_collection_is_under_content_and_under_its_folder_and_no_other_page_is_under_a_heading(
) {
    let all = vec![coll("articles", "Writing", 1), coll("authors", "", 2)];
    assert_eq!(
        headings_of("content:articles", &all),
        ["content", "folder:Writing"]
    );
    assert_eq!(headings_of("content:authors", &all), ["content"]);
    assert!(headings_of("content:gone", &all).is_empty());
    assert!(headings_of("users", &all).is_empty() && headings_of("home", &all).is_empty());
}

#[test]
fn files_is_never_in_content_with_or_without_a_group_and_a_place_of_its_own() {
    // Issue #1847. Closest test: `collections_on_their_own_come_first_and_each_group_name_is_a_folder`, which held `files` among the
    // project's collections; this one adds the group and the place a project may have given it.
    for group in ["", "Writing", "  "] {
        let all = vec![coll("articles", "", 1), coll("files", group, -5)];
        let seen: Vec<&str> = folders(&all)
            .iter()
            .flat_map(|f| f.collections.iter().map(|c| c.name.as_str()))
            .collect();
        assert_eq!(seen, ["articles"], "group {group:?}");
    }
    assert!(
        folders(&[coll("files", "Writing", 0)]).is_empty(),
        "no folder holds only files"
    );
}

#[test]
fn the_files_page_is_under_the_files_heading_and_the_section_needs_the_right_to_read_files() {
    let all = vec![coll("articles", "", 1), coll("files", "Writing", 2)];
    assert_eq!(headings_of("files", &all), [FILES]);
    assert_eq!(crate::i18n::text(FILES_HEADING, &[]), "Files");
    assert!(![CONTENT, MAIN].contains(&FILES) && GROUPS.iter().all(|g| g.id != FILES));
    assert!(shows_files(
        |need| matches!(need, crate::router::Need::Grant(on, a) if on == "files" && *a == "select")
    ));
    assert!(
        !shows_files(|_| false),
        "no right to read files: no section"
    );
}

#[test]
fn the_list_of_the_data_model_keeps_the_files_in_the_order_the_sidebar_had() {
    // Issue #1847. Closest test: `files_is_never_in_content_with_or_without_a_group_and_a_place_of_its_own`, the other half of the same rule.
    let all = vec![coll("articles", "", 1), coll("files", "Writing", 2)];
    let made = folders_with_files(&all);
    let seen: Vec<(Option<&str>, Vec<&str>)> = made.iter().map(|f| (f.name, names(f))).collect();
    assert_eq!(
        seen,
        [(None, vec!["articles"]), (Some("Writing"), vec!["files"])]
    );
}
