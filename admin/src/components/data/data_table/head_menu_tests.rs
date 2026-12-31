//! Tests of the lines of the heading menu (issue #513). Closest existing tests: `menu_entries` tests in `columns_tests.rs`, which cover the
//! Columns menu's moves; this menu has its own lines (sort, hide, filter), so they get their own file.

use super::super::columns::ColumnLayout;
use super::super::types::Column;
use super::{items, layout_change, opens_menu, width_step, Id, Item};
use dioxus::prelude::Key;

fn cols() -> Vec<Column> {
    vec![
        Column::new("title", "Title"),
        Column::new("views", "Views"),
        Column::new("date", "Date"),
    ]
}

fn find(list: &[Item], id: Id) -> (bool, bool) {
    let i = list.iter().find(|i| i.id == id);
    i.map_or((false, false), |i| (i.disabled, i.on))
}

/// A person opens the menu with the context-menu key or Shift+F10, and with no other key.
#[test]
fn the_context_menu_key_and_shift_f10_open_the_menu_and_nothing_else_does() {
    assert!(opens_menu(&Key::ContextMenu, false));
    assert!(opens_menu(&Key::F10, true));
    assert!(!opens_menu(&Key::F10, false), "F10 alone is the browser's");
    assert!(!opens_menu(&Key::Enter, true));
}

#[test]
fn the_first_column_cannot_move_left_and_the_last_cannot_move_right() {
    let l = ColumnLayout::from_defaults(&cols());
    let first = items(&l, "title", &None, true, false);
    assert!(find(&first, Id::Left).0 && !find(&first, Id::Right).0);
    let last = items(&l, "date", &None, true, false);
    assert!(!find(&last, Id::Left).0 && find(&last, Id::Right).0);
}

/// Hidden columns are passed over, as the Columns menu's buttons do: with the columns after it hidden, the last shown one cannot move right.
#[test]
fn a_move_counts_only_the_shown_columns() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.toggle_visible("date");
    assert!(find(&items(&l, "views", &None, true, false), Id::Right).0);
}

#[test]
fn the_pin_line_shows_when_the_column_is_pinned_and_the_sorted_direction_is_marked() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.toggle_pin("views", None);
    let sorted = Some(("views".to_string(), true));
    let list = items(&l, "views", &sorted, true, false);
    assert!(find(&list, Id::Pin).1);
    assert!(find(&list, Id::SortDesc).1 && !find(&list, Id::SortAsc).1);
    let other = items(&l, "title", &sorted, true, false);
    assert!(
        !find(&other, Id::SortDesc).1,
        "another column's sort is not marked"
    );
}

#[test]
fn the_last_shown_column_cannot_be_hidden() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.toggle_visible("views");
    l.toggle_visible("date");
    assert!(find(&items(&l, "title", &None, true, false), Id::Hide).0);
}

#[test]
fn sort_and_filter_lines_are_there_only_when_the_column_can_use_them() {
    let l = ColumnLayout::from_defaults(&cols());
    let ids = |s: bool, f: bool| -> Vec<Id> {
        items(&l, "title", &None, s, f)
            .iter()
            .map(|i| i.id)
            .collect()
    };
    assert!(ids(true, true).contains(&Id::SortAsc) && ids(true, true).contains(&Id::Filter));
    assert!(!ids(false, true).contains(&Id::SortAsc) && !ids(false, true).contains(&Id::SortDesc));
    assert!(!ids(true, false).contains(&Id::Filter));
}

fn order(l: &ColumnLayout) -> Vec<String> {
    l.columns.iter().map(|c| c.key.clone()).collect()
}

/// The Move left and Move right lines change the order of the columns by one place, and Hide and Pin change the column's state.
#[test]
fn the_move_hide_and_pin_lines_change_the_layout() {
    let mut l = ColumnLayout::from_defaults(&cols());
    layout_change(Id::Right).expect("Move right changes the layout")(&mut l, "title", None);
    assert_eq!(order(&l), ["views", "title", "date"]);
    layout_change(Id::Left).expect("Move left changes the layout")(&mut l, "date", None);
    assert_eq!(order(&l), ["views", "date", "title"]);
    layout_change(Id::Hide).expect("Hide changes the layout")(&mut l, "date", None);
    assert!(l.columns.iter().any(|c| c.key == "date" && !c.visible));
    layout_change(Id::Pin).expect("Pin changes the layout")(&mut l, "views", Some(213));
    assert!(
        l.columns
            .iter()
            .any(|c| c.key == "views" && c.pinned && c.width == Some(213)),
        "the pin keeps the width the column has"
    );
}

/// Make narrower and Make wider move an edge by one step each way; no other line does, and the layout's resize turns the step into a width.
#[test]
fn the_width_lines_step_the_edge_by_the_menu_step_and_no_other_line_does() {
    let (narrower, wider) = (width_step(Id::Narrower), width_step(Id::Wider));
    assert!(narrower.is_some_and(|s| s < 0) && wider.is_some_and(|s| s > 0));
    assert_eq!(narrower.map(|s| -s), wider);
    let mut l = ColumnLayout::from_defaults(&cols());
    l.resize("views", 200, 80, None);
    let width = |l: &ColumnLayout| {
        l.columns
            .iter()
            .find(|c| c.key == "views")
            .and_then(|c| c.width)
    };
    assert_eq!(width(&l), Some(200));
    l.resize("views", (200 + wider.unwrap_or(0)) as u32, 80, None);
    assert!(width(&l) > Some(200));
    for id in [
        Id::SortAsc,
        Id::SortDesc,
        Id::Hide,
        Id::Pin,
        Id::Left,
        Id::Right,
        Id::Filter,
    ] {
        assert_eq!(width_step(id), None, "{id:?} is not a width line");
    }
    for id in [
        Id::SortAsc,
        Id::SortDesc,
        Id::Narrower,
        Id::Wider,
        Id::Filter,
    ] {
        assert!(
            layout_change(id).is_none(),
            "{id:?} does not change the layout"
        );
    }
}

/// A hidden column has no heading to open the menu from, and its "Hide column" line would show it again: it has no lines (the Columns
/// menu's "…" button waits too).
#[test]
fn a_hidden_column_has_no_menu_lines() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.toggle_visible("date");
    assert!(items(&l, "date", &None, true, true).is_empty());
    assert!(!items(&l, "views", &None, true, true).is_empty());
}

/// Closest: `the_width_lines_step_the_edge_by_the_menu_step_and_no_other_line_does`, which steps a width; this line takes it back (issue #1321: a
/// mouse user who pinned and unpinned a column had no way to the automatic width but resetting the whole layout, and the edge with its Home
/// key is not drawn on a phone).
#[test]
fn the_reset_width_line_is_there_when_a_width_can_be_taken_back() {
    let mut l = ColumnLayout::from_defaults(&cols());
    let reset = |l: &ColumnLayout| find(&items(l, "views", &None, true, false), Id::ResetWidth);
    assert_eq!(
        reset(&l),
        (true, false),
        "nobody sized it: nothing to reset"
    );
    l.resize("views", 200, 80, None);
    assert_eq!(reset(&l), (false, false), "a width a person set");
    l.toggle_pin("views", Some(200));
    l.toggle_pin("views", Some(200));
    assert_eq!(
        reset(&l),
        (false, false),
        "unpinned again, the pin left its width"
    );
    layout_change(Id::ResetWidth).expect("the line changes the layout")(&mut l, "views", None);
    assert_eq!(l.columns[1].width, None, "as wide as its content again");
    assert_eq!(reset(&l), (true, false));
    l.toggle_pin("views", Some(200));
    assert_eq!(
        reset(&l),
        (false, false),
        "a pinned column fits its content instead"
    );
    assert_eq!(width_step(Id::ResetWidth), None);
}
