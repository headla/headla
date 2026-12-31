//! Resizing a column: dragging its edge, the arrow keys on the focused edge, Enter to fit the column to its content, and the Wider and
//! Narrower buttons of the Columns menu. The mouse follows with a full-screen overlay until the button is released.

use super::table_state::{Resizing, Table};
use super::types::Column;
use dioxus::prelude::*;

/// Pixels an arrow key moves an edge; Shift makes it a bigger step.
const STEP: i32 = 8;
const BIG_STEP: i32 = 32;
/// Pixels the Wider and Narrower buttons of the Columns menu move an edge.
pub const MENU_STEP: i32 = BIG_STEP;

/// The id of a column header cell.
pub fn header_id(list: &str, key: &str) -> String {
    format!("dt-{list}-th-{key}")
}

/// The id of the card around a list.
pub fn card_id(list: &str) -> String {
    format!("dt-{list}-card")
}

/// The current width of an element in pixels.
fn measure(id: &str) -> Option<f64> {
    crate::platform::measure::width_of(id)
}

/// Mouse down on a handle: remember where and how wide the column was.
pub fn begin(table: Table, col: &Column, start_x: f64) {
    let mut resizing = table.resizing;
    let width = measure(&header_id(&table.list.peek(), &col.key)).unwrap_or(col.min as f64);
    resizing.set(Some(Resizing {
        key: col.key.clone(),
        start_x,
        start_width: width,
        min: col.min,
    }));
}

/// The width a column gets when the mouse is at `x`: not under its minimum, or under the width it started with when that is less.
pub fn width_at(r: &Resizing, x: f64) -> f64 {
    (r.start_width + x - r.start_x).max(f64::from(r.min).min(r.start_width))
}

/// What a key does on a focused edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EdgeKey {
    /// Enter: the column takes the width its content needs.
    Fit,
    /// Home: the column forgets the width set for it and is as wide as its content again.
    Unset,
    /// An arrow: the edge moves by this many pixels.
    Move(i32),
    /// Any other key does nothing here.
    Other,
}

/// The meaning of a key on a focused edge: arrows move it 8 px (32 with Shift), Enter fits, Home forgets the set width. A pinned
/// column keeps a fixed width, so Home is not taken there and does not change it (issue #248 review).
pub fn edge_key(key: &str, shift: bool, pinned: bool) -> EdgeKey {
    let step = if shift { BIG_STEP } else { STEP };
    let unset = if pinned {
        EdgeKey::Other
    } else {
        EdgeKey::Unset
    };
    match key {
        "Enter" => EdgeKey::Fit,
        "Home" => unset,
        "ArrowLeft" => EdgeKey::Move(-step),
        "ArrowRight" => EdgeKey::Move(step),
        _ => EdgeKey::Other,
    }
}

/// Make the column as wide as its content needs (within its minimum and the widest a column can be): what a double-click
/// or Enter on its edge does.
pub fn fit(table: Table, cols: &[Column], key: &str) {
    let id = header_id(&table.list.peek(), key);
    if let Some(Some(needed)) = crate::platform::measure::needed_widths(&[id]).first() {
        table.resize_to(cols, key, needed.ceil(), None);
    }
}

/// Move the column's edge by `step` pixels from where it is now. Nothing moves when the header cannot be measured.
pub fn nudge(table: Table, cols: &[Column], key: &str, step: i32) {
    let now = measure(&header_id(&table.list.peek(), key));
    if let Some(width) = nudged(now, step) {
        table.resize_to(cols, key, width, now);
    }
}

/// The width an edge at `now` pixels gets when moved by `step`: none when its width is not known.
fn nudged(now: Option<f64>, step: i32) -> Option<f64> {
    now.map(|w| w + f64::from(step))
}

/// Covers the page while a handle is dragged, so the mouse is followed even
/// when it leaves the header.
#[component]
pub fn ResizeOverlay(table: Table, columns: Vec<Column>) -> Element {
    let mut resizing = table.resizing;
    let Some(r) = resizing() else {
        return rsx! {};
    };
    let key = r.key.clone();
    rsx! {
        div {
            class: "dt-resize-overlay",
            "data-testid": "resize-overlay",
            onmousemove: move |e| table.resize_to(&columns, &key, width_at(&r, e.client_coordinates().x), Some(r.start_width)),
            onmouseup: move |_| resizing.set(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_width_follows_the_mouse_and_has_a_floor() {
        let r = Resizing {
            key: "a".into(),
            start_x: 200.0,
            start_width: 150.0,
            min: 100,
        };
        assert_eq!(width_at(&r, 200.0), 150.0);
        assert_eq!(width_at(&r, 260.0), 210.0);
        assert_eq!(width_at(&r, 120.0), 100.0, "not below the minimum");
        let narrow = Resizing {
            start_width: 80.0,
            ..r
        };
        assert_eq!(width_at(&narrow, 201.0), 81.0, "it does not jump there");
        assert_eq!(width_at(&narrow, 120.0), 80.0, "nor get any narrower");
        assert_eq!(
            header_id("items.articles", "title"),
            "dt-items.articles-th-title"
        );
    }

    /// Closest existing test: `the_width_follows_the_mouse_and_has_a_floor`. The keys are a second way to move the same edge with
    /// their own steps, so they are checked on their own here (issue #248).
    #[test]
    fn the_keys_move_an_edge_fit_it_or_share_the_space() {
        assert_eq!(edge_key("ArrowRight", false, false), EdgeKey::Move(8));
        assert_eq!(edge_key("ArrowLeft", false, false), EdgeKey::Move(-8));
        assert_eq!(edge_key("ArrowRight", true, false), EdgeKey::Move(32));
        assert_eq!(edge_key("ArrowLeft", true, false), EdgeKey::Move(-32));
        assert_eq!(edge_key("Enter", false, false), EdgeKey::Fit);
        assert_eq!(edge_key("Home", false, false), EdgeKey::Unset);
        assert_eq!(
            edge_key("Home", false, true),
            EdgeKey::Other,
            "a pinned column keeps its fixed width: Home is not taken"
        );
        assert_eq!(
            edge_key("a", false, false),
            EdgeKey::Other,
            "other keys do nothing here"
        );
    }

    /// Issue #248 review: an edge that cannot be measured does not move (a Wider press would have set the column to its minimum).
    #[test]
    fn an_edge_that_cannot_be_measured_stays_where_it_is() {
        assert_eq!(nudged(Some(200.0), 32), Some(232.0));
        assert_eq!(nudged(Some(200.0), -8), Some(192.0));
        assert_eq!(nudged(None, 32), None);
    }
}
