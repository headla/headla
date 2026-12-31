//! Tests of the placement of a popover: below its trigger when it fits, above when it does not,
//! scrolling when neither side has room, and never outside the window (issue #99).

use super::*;

const VIEW: (f64, f64) = (1440.0, 700.0);

fn button(x: f64, y: f64) -> Rect {
    Rect {
        x,
        y,
        w: 90.0,
        h: 30.0,
    }
}

#[test]
fn a_popover_that_fits_below_opens_below_the_trigger_with_its_right_edges_together() {
    let p = place(
        button(1200.0, 100.0),
        (320.0, 300.0),
        VIEW,
        Align::End,
        false,
    );
    assert!(!p.above && p.max_height.is_none());
    assert_eq!(p.top, 100.0 + 30.0 + GAP);
    assert_eq!(p.left, 1200.0 + 90.0 - 320.0);
}

#[test]
fn the_columns_panel_that_does_not_fit_below_flips_above_the_trigger() {
    // A button near the bottom of a 700 px window: 360 px of panel need the room above.
    let p = place(
        button(1200.0, 560.0),
        (320.0, 360.0),
        VIEW,
        Align::End,
        false,
    );
    assert!(p.above && p.max_height.is_none());
    assert_eq!(
        p.top + 360.0 + GAP,
        560.0,
        "its bottom edge sits above the trigger"
    );
    assert!(p.top >= MARGIN);
    // Its bottom edge is held to the trigger (issue #393): a list that a search makes shorter stays against its field, never
    // floating above it with a gap.
    assert_eq!(p.bottom, Some(VIEW.1 - (560.0 - GAP)));
    let below = place(
        button(1200.0, 100.0),
        (320.0, 300.0),
        VIEW,
        Align::End,
        false,
    );
    assert_eq!(
        below.bottom, None,
        "a popover below its trigger is held by its top"
    );
}

#[test]
fn when_neither_side_has_room_it_takes_the_larger_side_and_scrolls() {
    // 900 px of content in a 700 px window, trigger in the middle but nearer the bottom.
    let p = place(
        button(400.0, 400.0),
        (320.0, 900.0),
        VIEW,
        Align::Start,
        false,
    );
    let above_room = 400.0 - GAP - MARGIN;
    assert!(p.above, "the top has more room (386 against 256)");
    assert_eq!(p.max_height, Some(above_room));
    assert_eq!(p.top, MARGIN, "it starts at the margin and scrolls inside");
    // And at the top of the page the room is below.
    let low = place(
        button(400.0, 20.0),
        (320.0, 900.0),
        VIEW,
        Align::Start,
        false,
    );
    assert!(!low.above);
    assert_eq!(low.max_height, Some(VIEW.1 - MARGIN - (20.0 + 30.0 + GAP)));
}

#[test]
fn every_part_of_a_scrolling_popover_stays_inside_the_window() {
    for y in [0.0, 50.0, 200.0, 350.0, 500.0, 650.0, 690.0] {
        for h in [100.0, 400.0, 800.0, 3000.0] {
            let p = place(button(700.0, y), (320.0, h), VIEW, Align::End, false);
            let shown = p.max_height.map_or(h, |m| m.min(h));
            assert!(p.top >= MARGIN - 0.001, "y {y} h {h}: top {}", p.top);
            assert!(
                p.top + shown <= VIEW.1 - MARGIN + 0.001,
                "y {y} h {h}: bottom {}",
                p.top + shown
            );
        }
    }
}

#[test]
fn the_popover_never_leaves_the_window_sideways() {
    let right = place(
        button(1400.0, 100.0),
        (320.0, 100.0),
        VIEW,
        Align::Start,
        false,
    );
    assert_eq!(right.left, VIEW.0 - MARGIN - 320.0);
    let left = place(button(0.0, 100.0), (320.0, 100.0), VIEW, Align::End, false);
    assert_eq!(left.left, MARGIN);
    let phone = place(
        button(300.0, 100.0),
        (320.0, 100.0),
        (375.0, 812.0),
        Align::End,
        false,
    );
    assert!(phone.left >= MARGIN && phone.left + 320.0 <= 375.0 - MARGIN);
}

#[test]
fn a_tooltip_prefers_above_the_cell_and_is_centred_on_it() {
    let cell = Rect {
        x: 500.0,
        y: 300.0,
        w: 200.0,
        h: 46.0,
    };
    let tip = place(cell, (120.0, 28.0), VIEW, Align::Center, true);
    assert!(tip.above);
    assert_eq!(tip.top, 300.0 - GAP - 28.0);
    assert_eq!(tip.left, 500.0 + (200.0 - 120.0) / 2.0);
    // At the very top of the window it goes below instead of off the screen.
    let top_cell = Rect {
        x: 500.0,
        y: 10.0,
        w: 200.0,
        h: 46.0,
    };
    assert!(!place(top_cell, (120.0, 28.0), VIEW, Align::Center, true).above);
}
