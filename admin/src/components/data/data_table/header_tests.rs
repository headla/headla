//! Tests of the header's cell classes, offsets and edges.

// Closest existing test: `a_pinned_fixed_column_keeps_its_width_and_a_dragged_one_wins` in `columns_tests.rs`, which is at the size
// limit; this checks the style a cell gets, not the layout.
use super::super::columns::ColumnLayout;
use super::super::types::Column;
use super::{cell_class, has_edge, pin_style};

/// Issue #248 found the Title header 44 px off its column after an unpin: an empty style is not written to the page, so the
/// offset stayed. The offset is a custom property only a pinned cell reads, so a kept one cannot shift an unpinned cell.
#[test]
fn an_unpinned_cell_sets_its_offset_back_so_a_kept_style_cannot_shift_it() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.toggle_pin("title", Some(150));
    let v = l.view(&cols(), true);
    assert_eq!(pin_style(&v.cols[0]), "--pin:44px;--pin-phone:44px");
    l.toggle_pin("title", Some(150));
    let v = l.view(&cols(), true);
    assert!(
        !cell_class(&v.cols[0]).contains("pinned"),
        "no rule reads its kept offset"
    );
}

fn cols() -> Vec<Column> {
    vec![
        Column::new("title", "Title").min(150),
        Column::new("views", "Views").min(80),
    ]
}

/// Issue #248 review: every column a person can resize shows the same edge, the last one with a heading too; a column of buttons
/// with no heading after it still ends the dividers (`the_last_column_with_a_heading_ends_the_dividers`).
#[test]
fn every_named_column_has_an_edge_unless_buttons_follow_it() {
    let v = ColumnLayout::from_defaults(&cols()).view(&cols(), true);
    assert!(
        has_edge(&v, 0) && has_edge(&v, 1),
        "Title and the last column, Views, both have an edge"
    );
    let mut with_buttons = cols();
    with_buttons.push(Column::new("actions", ""));
    let v = ColumnLayout::from_defaults(&with_buttons).view(&with_buttons, false);
    assert!(has_edge(&v, 0));
    assert!(
        !has_edge(&v, 1),
        "no divider stands between Views and the buttons"
    );
    assert!(!has_edge(&v, 2), "the buttons are not resized");
}

#[test]
fn a_column_hidden_on_a_phone_is_marked_in_its_view_and_on_its_cells() {
    // Moved from `columns_tests.rs`, which is at the size limit; `cols()` is shared, so this test has its own.
    let defs = vec![
        Column::new("when", "When").min(120).grow(),
        Column::new("item", "Item").min(140).hidden_on_phone(),
    ];
    let v = ColumnLayout::from_defaults(&defs).view(&defs, false);
    assert!(!v.cols[0].hidden_on_phone && v.cols[1].hidden_on_phone);
    assert_eq!(cell_class(&v.cols[0]), "dt-cell");
    assert_eq!(cell_class(&v.cols[1]), "dt-cell dt-hidden-on-phone");
}
