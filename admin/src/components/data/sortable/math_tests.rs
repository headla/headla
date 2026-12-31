//! Tests of the sortable list arithmetic: the place under the pointer, the edge scroll speed, one move, one step and the locked start.

use super::{edge_speed, gap_step, in_whole, moved, slot_at, snap_shift, stepped};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Four rows of 40 px from y = 100.
fn rows() -> Vec<Option<(f64, f64)>> {
    (0..4)
        .map(|i| Some((100.0 + 40.0 * i as f64, 140.0 + 40.0 * i as f64)))
        .collect()
}

#[test]
fn the_place_is_the_number_of_other_rows_whose_middle_is_before_the_pointer() {
    // Row 1 is held. The others' middles are 120, 200 and 240.
    assert_eq!(slot_at(&rows(), 1, 90.0, 0), 0, "above every row");
    assert_eq!(
        slot_at(&rows(), 1, 125.0, 0),
        1,
        "just past the first row's middle"
    );
    assert_eq!(slot_at(&rows(), 1, 210.0, 0), 2);
    assert_eq!(
        slot_at(&rows(), 1, 900.0, 0),
        3,
        "below every row: the last place, not past it"
    );
}

#[test]
fn a_row_never_goes_before_the_places_that_are_locked() {
    assert_eq!(
        slot_at(&rows(), 2, 0.0, 1),
        1,
        "the first row (the ID field) keeps its place"
    );
    assert_eq!(slot_at(&rows(), 2, 0.0, 0), 0);
    assert_eq!(stepped(1, -1, 4, 1), 1);
    assert_eq!(stepped(1, -1, 4, 0), 0);
    assert_eq!(stepped(3, 1, 4, 1), 3, "and not past the last");
}

#[test]
fn a_row_that_is_not_on_the_page_is_not_counted() {
    let mut spans = rows();
    spans[0] = None;
    assert_eq!(slot_at(&spans, 3, 900.0, 0), 2);
    assert_eq!(slot_at(&[], 0, 5.0, 0), 0);
}

#[test]
fn the_list_scrolls_towards_the_edge_the_item_is_near_and_faster_the_closer_it_is() {
    assert_eq!(edge_speed(300.0, 100.0, 500.0), 0.0, "in the middle");
    let near = edge_speed(140.0, 100.0, 500.0);
    let at = edge_speed(100.0, 100.0, 500.0);
    assert!(
        near < 0.0 && at < near,
        "towards the start, faster at the edge: {near} {at}"
    );
    assert_eq!(at, -18.0, "the fastest is 18 px a tick");
    assert_eq!(
        edge_speed(900.0, 100.0, 500.0),
        18.0,
        "beyond the end is as fast as the end"
    );
    assert!(edge_speed(480.0, 100.0, 500.0) > 0.0);
    assert!(
        edge_speed(5.0, 0.0, 0.0).abs() <= 18.0,
        "an area with no height never divides by zero"
    );
}

#[test]
fn an_item_is_moved_to_a_place_and_nothing_changes_when_it_stays() {
    let order = names(&["id", "a", "b", "c"]);
    assert_eq!(moved(&order, "a", 3), Some(names(&["id", "b", "c", "a"])));
    assert_eq!(moved(&order, "c", 1), Some(names(&["id", "c", "a", "b"])));
    assert_eq!(moved(&order, "a", 1), None, "the same place");
    assert_eq!(moved(&order, "nope", 1), None);
    assert_eq!(
        moved(&order, "id", 99),
        Some(names(&["a", "b", "c", "id"])),
        "kept inside the list"
    );
}

#[test]
fn the_rows_of_a_page_take_the_places_the_page_had_in_the_whole_list() {
    let full = names(&["id", "a", "b", "c", "d", "e"]);
    let shown = names(&["a", "c", "e"]);
    let now = names(&["e", "a", "c"]);
    assert_eq!(
        in_whole(&full, &shown, &now),
        names(&["id", "e", "b", "a", "d", "c"])
    );
    assert_eq!(
        in_whole(&full, &full, &full),
        full,
        "the whole list shown and not changed"
    );
}

/// Closest test: the one it replaces (`clear_of_line`, which moved a held item off the line only when the line ran through it): a held
/// item that hangs where the pointer is lay over its neighbours, so it now takes the place of the gap itself.
#[test]
fn a_held_item_is_drawn_in_the_gap_it_would_land_in() {
    let spans = rows();
    // Row 3 (220..260) held, landing at place 1 (140..180 at rest): it is drawn 80 px up, in the gap row 1 leaves when it steps down.
    assert_eq!(snap_shift(&spans, 3, 1), -80.0);
    // Row 0 held, landing at place 2: the rows it passes step up by 40, so it is drawn with its bottom on the bottom of row 2.
    assert_eq!(snap_shift(&spans, 0, 2), 80.0);
    assert_eq!(snap_shift(&spans, 2, 2), 0.0, "no move, no shift");
    assert_eq!(
        snap_shift(&spans, 9, 1),
        0.0,
        "an item that is not on the page"
    );
}

/// Closest test: `slot_at` tests above say where the item lands; none says how the items it passes make room, which `gap_step` does.
#[test]
fn the_items_a_held_item_passes_step_aside_by_its_size() {
    // Item 4 held, landing at place 1: places 1, 2 and 3 move down; the others stay.
    let steps: Vec<f64> = (0..6).map(|p| gap_step(4, 1, 70.0, p)).collect();
    assert_eq!(steps, [0.0, 70.0, 70.0, 70.0, 0.0, 0.0]);
    // Item 1 held, landing at place 3: places 2 and 3 move up.
    let steps: Vec<f64> = (0..6).map(|p| gap_step(1, 3, 70.0, p)).collect();
    assert_eq!(steps, [0.0, 0.0, -70.0, -70.0, 0.0, 0.0]);
    assert_eq!(gap_step(2, 2, 70.0, 2), 0.0, "no move, no gap");
}
