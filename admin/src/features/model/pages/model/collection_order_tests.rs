//! The collections put in order by hand: the order of the sidebar, and the folder a dropped collection takes.
//! Closest test: `folders_are_the_sidebar_order` in `app/shell/groups_tests.rs`, which holds the order of the sidebar; these hold what a
//! drop makes of it.

use super::{arranged, dropped, sidebar_order};
use crate::app::state::CollectionInfo;

fn c(name: &str, group: &str, sort: i32) -> CollectionInfo {
    CollectionInfo {
        name: name.into(),
        group: group.into(),
        sort,
        ..Default::default()
    }
}

fn names(list: &[CollectionInfo]) -> Vec<&str> {
    list.iter().map(|c| c.name.as_str()).collect()
}

fn list() -> Vec<CollectionInfo> {
    vec![
        c("a", "", 1),
        c("b", "News", 2),
        c("d", "", 3),
        c("e", "News", 4),
    ]
}

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_list_is_in_the_order_of_the_sidebar() {
    assert_eq!(
        names(&sidebar_order(&list())),
        vec!["a", "d", "b", "e"],
        "on their own first, then the folder"
    );
}

#[test]
fn a_dropped_collection_is_in_the_folder_of_the_row_it_lands_beside_and_on_its_own_at_the_top() {
    let all = sidebar_order(&list());
    let shown = owned(&["a", "d", "b", "e"]);
    // `a` dropped between b and e: it joins the folder News.
    let joined = dropped(&all, &shown, &owned(&["d", "b", "a", "e"]), "a");
    assert_eq!(
        joined,
        vec![
            ("d".into(), None),
            ("b".into(), None),
            ("a".into(), Some("News".into())),
            ("e".into(), None)
        ]
    );
    // `e` dropped at the top: on its own, out of the folder.
    let out = dropped(&all, &shown, &owned(&["e", "a", "d", "b"]), "e");
    assert_eq!(out[0], ("e".into(), Some(String::new())));
    assert!(
        out[1..].iter().all(|(_, g)| g.is_none()),
        "the others keep their folders"
    );
}

#[test]
fn a_collection_moved_inside_its_folder_stays_in_it_also_as_the_first_or_the_last() {
    let all = sidebar_order(&list());
    let shown = owned(&["a", "d", "b", "e"]);
    // `e` above `b`: the first of News, not out of it.
    let first = dropped(&all, &shown, &owned(&["a", "d", "e", "b"]), "e");
    assert_eq!(first[2], ("e".into(), Some("News".into())));
    // `b` below `e`: the last of News.
    let last = dropped(&all, &shown, &owned(&["a", "d", "e", "b"]), "b");
    assert_eq!(last[3], ("b".into(), Some("News".into())));
}

// Closest test: `a_dropped_collection_is_in_the_folder_of_the_row_it_lands_beside_and_on_its_own_at_the_top`, which starts from a list
// with a collection on its own; this one has every collection in a folder, so it cannot extend that list.
#[test]
fn with_every_collection_in_a_folder_the_top_place_is_a_way_out() {
    let all = sidebar_order(&[c("x", "News", 1), c("y", "News", 2), c("z", "Docs", 3)]);
    let shown = owned(&["x", "y", "z"]);
    let top = dropped(&all, &shown, &owned(&["z", "x", "y"]), "z");
    assert_eq!(top[0], ("z".into(), Some(String::new())), "top: on its own");
    let end = dropped(&all, &shown, &owned(&["y", "z", "x"]), "x");
    assert_eq!(
        end[2],
        ("x".into(), Some("Docs".into())),
        "bottom: the folder above"
    );
    let stays = dropped(&all, &shown, &owned(&["y", "x", "z"]), "x");
    assert_eq!(
        stays[1],
        ("x".into(), Some("News".into())),
        "inside its folder"
    );
}

#[test]
fn a_search_that_narrows_the_list_keeps_the_rows_it_hides_in_place() {
    let all = sidebar_order(&list());
    // Only b and a are shown (in the order a, b); they swap, and d and e stay where they were.
    let places = dropped(&all, &owned(&["a", "b"]), &owned(&["b", "a"]), "b");
    let order: Vec<&str> = places.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(order, vec!["b", "d", "a", "e"]);
}

#[test]
fn the_order_just_dropped_shows_with_its_folder_until_the_server_answers() {
    let places = vec![
        ("b".to_string(), Some(String::new())),
        ("a".to_string(), None),
    ];
    let shown = arranged(&list(), Some(&places));
    assert_eq!(names(&shown), vec!["b", "a", "d", "e"]);
    assert_eq!(shown[0].group, "", "b is out of its folder");
    assert_eq!(names(&arranged(&list(), None)), vec!["a", "d", "b", "e"]);
}
