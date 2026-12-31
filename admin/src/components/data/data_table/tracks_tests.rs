//! Tests of the grid tracks: the measured content widths (issue #248) and the phone's grid (issue #380).
//!
//! Closest existing test: `only_growing_columns_share_free_space_and_fill_the_row` and
//! `a_view_with_a_preview_column_has_a_track_at_its_end_and_only_one` in `columns_tests.rs`. That file is at the size limit, and these
//! check the measured content widths and the phone's grid, separate inputs and outputs of the grid.

use super::super::columns::{ColumnLayout, MAX_WIDTH, PREVIEW_WIDTH};
use super::super::grid::grid_style;
use super::super::header::{cell_class, lines_style};
use super::super::types::Column;
use super::Needs;

fn cols() -> Vec<Column> {
    vec![
        Column::new("title", "Title").min(150).grow(),
        Column::new("slug", "Slug").min(100).grow(),
        Column::new("views", "Views").min(80),
    ]
}

fn needs(pairs: &[(&str, u32)]) -> Needs {
    pairs.iter().map(|(k, w)| (k.to_string(), *w)).collect()
}

#[test]
fn a_measured_column_is_as_wide_as_its_content_and_the_last_one_takes_the_rest_of_the_row() {
    let l = ColumnLayout::from_defaults(&cols());
    let v = l.view_fitting(
        &cols(),
        true,
        &needs(&[("title", 263), ("slug", 149), ("views", 60)]),
    );
    assert_eq!(
        v.template,
        "44px minmax(150px,26fr) minmax(100px,14fr) minmax(80px,1fr)",
        "measured text columns share the free room in proportion to their content, so each is at least as wide as its content (issue #496)"
    );
    assert!(
        !v.filler,
        "the row ends at the card's edge: no empty track leaves the buttons after it alone (issue #248 review)"
    );
    assert_eq!(
        v.min_width,
        44 + 150 + 100 + 80,
        "below the minimums the table scrolls sideways"
    );
}

#[test]
fn a_dragged_width_wins_and_a_long_text_stops_at_the_widest_column() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.resize("slug", 220, 100, None);
    let v = l.view_fitting(&cols(), false, &needs(&[("title", 5000), ("slug", 149)]));
    assert_eq!(
        v.template,
        format!("minmax(150px,{}fr) 220px minmax(80px,1fr)", MAX_WIDTH / 10)
    );
    l.resize("views", 120, 80, None);
    let set = l.view_fitting(&cols(), false, &needs(&[("title", 5000), ("slug", 149)]));
    assert!(
        !set.filler,
        "a last column a person sized keeps its width: the measured growing title takes the rest (issue #496)"
    );
}

#[test]
fn a_last_column_of_buttons_takes_the_rest_so_they_end_at_the_card_edge() {
    let mut defs = cols();
    defs.push(Column::new("actions", "").min(232));
    let l = ColumnLayout::from_defaults(&defs);
    let v = l.view_fitting(
        &defs,
        false,
        &needs(&[
            ("title", 263),
            ("slug", 149),
            ("views", 60),
            ("actions", 240),
        ]),
    );
    assert_eq!(
        v.template,
        "minmax(150px,26fr) minmax(100px,14fr) 80px minmax(232px,1fr)"
    );
    assert!(!v.filler, "the buttons' column is the end of the row");
}

/// Issue #1213: what the rows need never moves a pinned column or the ones after it, and unpinned it still has the width it had.
#[test]
fn a_pinned_column_does_not_follow_the_content_of_the_rows() {
    let mut l = ColumnLayout::from_defaults(&cols());
    l.toggle_pin("title", Some(285));
    l.toggle_pin("views", Some(90));
    for title in [60, 285, 5000] {
        let needs = needs(&[("title", title), ("views", title)]);
        let v = l.view_fitting(&cols(), false, &needs);
        let at: Vec<_> = v.cols.iter().map(|c| (c.width, c.left)).collect();
        assert_eq!(
            at[..2],
            [(Some(285), Some(0)), (Some(90), Some(285))],
            "the rows need {title}px"
        );
    }
    l.toggle_pin("title", None);
    let v = l.view_fitting(&cols(), false, &needs(&[("title", 200), ("views", 60)]));
    assert_eq!(v.template, "90px 285px minmax(100px,1fr)");
}

#[test]
fn before_the_content_is_measured_growing_columns_share_the_space() {
    let l = ColumnLayout::from_defaults(&cols());
    let v = l.view_fitting(&cols(), false, &Needs::default());
    assert_eq!(v.template, "minmax(150px,15fr) minmax(100px,10fr) 80px");
    assert!(!v.filler);
    // One growing column measured, the other not (e.g. a column just shown): both shares are on the same scale (a tenth of the width),
    // so the unmeasured one still gets its fair part of the free room (issue #496 review).
    let mixed = l.view_fitting(&cols(), false, &needs(&[("title", 300)]));
    assert_eq!(
        mixed.template,
        "minmax(150px,30fr) minmax(100px,10fr) minmax(80px,1fr)"
    );
}

/// Three columns, the last one not on a phone; the tests of pinning (`pins.rs`) use them too.
pub(in super::super) fn phone_cols() -> Vec<Column> {
    vec![
        Column::new("title", "Title").min(150).grow(),
        Column::new("status", "Status"),
        Column::new("views", "Views").min(80).hidden_on_phone(),
    ]
}

#[test]
fn a_column_not_on_a_phone_leaves_the_phone_grid_only() {
    let all: Vec<Column> = phone_cols().into_iter().take(2).collect();
    let v = ColumnLayout::from_defaults(&all)
        .view(&all, true)
        .with_preview();
    assert_eq!(v.phone_template, v.template, "every column is on a phone");
    let v = ColumnLayout::from_defaults(&phone_cols())
        .view(&phone_cols(), true)
        .with_preview();
    assert_eq!(
        v.template,
        format!("44px minmax(150px,15fr) 100px 80px {PREVIEW_WIDTH}px")
    );
    assert_eq!(
        v.phone_template,
        format!("44px minmax(150px,15fr) 100px {PREVIEW_WIDTH}px")
    );
    assert_eq!((v.min_width, v.phone_min_width), (434, 354));
    assert_eq!(
        v.cols
            .iter()
            .map(|c| !c.hidden_on_phone)
            .collect::<Vec<_>>(),
        [true, true, false]
    );
    assert_eq!(
        grid_style(&v),
        "--dt-cols:44px minmax(150px,15fr) 100px 80px 60px;--dt-min:434px;--dt-cols-phone:44px minmax(150px,15fr) 100px 60px;--dt-min-phone:354px",
        "the grid holds both templates (issue #1212); the style sheet picks the phone's below 600 px"
    );
    assert_eq!(
        lines_style(&v),
        "--dt-lines:3",
        "a row holds only its line count: a card has one line per column, however many"
    );
    assert!(cell_class(&v.cols[2]).contains("dt-hidden-on-phone"));
    assert!(!cell_class(&v.cols[1]).contains("dt-hidden-on-phone"));
}

// The closest test, the one above, has no column wider than 160 px, and such a column never yields; its other lines need its columns.
#[test]
fn a_wide_growing_column_yields_before_the_table_scrolls_under_the_preview_button() {
    // The article list with the summary panel open at 1440 px: the title gives up a third of its width, so the author is not under the
    // pinned preview button (issue #380). The shares stay as they were, so a wide window looks the same.
    let cols = vec![
        Column::new("title", "Title").min(260).grow(),
        Column::new("slug", "Slug").min(140).grow(),
        Column::new("author", "Author").min(150),
    ];
    let v = ColumnLayout::from_defaults(&cols)
        .view(&cols, true)
        .with_preview();
    assert_eq!(
        v.template,
        format!("44px minmax(173px,26fr) minmax(140px,14fr) 150px {PREVIEW_WIDTH}px")
    );
    assert_eq!(v.min_width, 44 + 173 + 140 + 150 + PREVIEW_WIDTH);
    assert!(
        v.min_width <= 788,
        "the card of the article list beside the panel at 1440 px"
    );
}

/// Issue #513 review: closest test is `a_measured_column_is_as_wide_as_its_content_and_the_last_one_takes_the_rest_of_the_row`, whose last column
/// needs less than its minimum; here the last column needs more, and takes a share like the growing columns, not a twentieth of the room.
#[test]
fn a_last_column_that_needs_more_than_its_minimum_shares_the_room_by_its_need() {
    let l = ColumnLayout::from_defaults(&cols());
    let v = l.view_fitting(
        &cols(),
        false,
        &needs(&[("title", 263), ("slug", 149), ("views", 200)]),
    );
    assert_eq!(
        v.template,
        "minmax(150px,26fr) minmax(100px,14fr) minmax(80px,20fr)"
    );
    assert!(!v.filler);
}

// Closest test: `a_wide_growing_column_yields_before_the_table_scrolls_under_the_preview_button` cannot be extended because its numbers are
// those of the default size; this is the same table at the text size a person chose (issue #269).
#[test]
fn the_columns_of_a_list_grow_with_the_text_size() {
    let at = |percent: u32| {
        let cols = vec![
            Column::new("title", "Title").min(260).grow(),
            Column::new("slug", "Slug").min(140).grow(),
            Column::new("author", "Author").min(151),
        ];
        let cols: Vec<Column> = cols.into_iter().map(|c| c.at(percent)).collect();
        ColumnLayout::from_defaults(&cols).view(&cols, false)
    };
    assert_eq!(
        at(100).template,
        "minmax(173px,26fr) minmax(140px,14fr) 151px"
    );
    // The slug is under the 160 px (208 px here) that never yield, so it keeps its whole width; the title still gives up a third.
    let larger = at(130);
    assert_eq!(
        larger.template,
        "minmax(225px,33fr) minmax(182px,18fr) 197px"
    );
    assert_eq!(larger.min_width, 225 + 182 + 197);
}
