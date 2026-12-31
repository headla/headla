//! The edge of a column header (issue #248): drag it to resize the column, or focus it and use the keys (arrows resize, Enter fits
//! the content, Home forgets the set width; a pinned column keeps a fixed width, so Home does not change it). It tells a screen
//! reader the column's width from the layout.

use super::columns::{limits, ViewCol};
use super::resize::{begin, edge_key, fit, nudge, EdgeKey};
use super::table_state::Table;
use super::types::Column;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// The width the edge of `col` says it has: the width a person set, else its content's width, within its `limits`.
/// Taken from the layout, not from the page, which still shows the width before the change being drawn.
fn edge_now(col: &ViewCol, min: u32, need: Option<u32>) -> u32 {
    let (least, most) = limits(min, col.width);
    col.width.or(need).unwrap_or(min).clamp(least, most)
}

/// The edge of a column: drag it, or focus it and use the keys (arrows resize, Enter fits the content, Home forgets the set width).
#[component]
pub fn Handle(table: Table, col: ViewCol, def: Column, columns: Vec<Column>) -> Element {
    let key = def.key.clone();
    let now = edge_now(&col, def.min, table.needs.read().get(&key).copied());
    let (pinned, (least, most)) = (col.pinned, limits(def.min, col.width));
    let (k_fit, k_home, k_arrow) = (key.clone(), key.clone(), key.clone());
    let (c_fit, c_home, c_arrow) = (columns.clone(), columns.clone(), columns.clone());
    rsx! {
        span {
            class: "dt-handle",
            role: "separator",
            tabindex: "0",
            "aria-orientation": "vertical",
            "aria-label": t!("components-data-table-resize", label = isolate(&def.label)),
            "aria-valuemin": least,
            "aria-valuemax": most,
            "aria-valuenow": now,
            "data-testid": "resize-{def.key}",
            draggable: "false",
            // The pointer is the edge's: the header it stands in must not pick itself up (issue #490).
            onpointerdown: move |e| e.stop_propagation(),
            onmousedown: move |e| {
                e.prevent_default();
                e.stop_propagation();
                begin(table, &def, e.client_coordinates().x);
            },
            onclick: move |e| e.stop_propagation(),
            ondoubleclick: move |e| {
                e.stop_propagation();
                fit(table, &c_fit, &k_fit);
            },
            onkeydown: move |e| {
                // The keys belong to the edge: the grid below does not move its row for them.
                e.stop_propagation();
                match edge_key(&e.key().to_string(), e.modifiers().shift(), pinned) {
                    EdgeKey::Fit => {
                        e.prevent_default();
                        fit(table, &c_home, &k_home);
                    }
                    EdgeKey::Unset => {
                        e.prevent_default();
                        table.change(&c_home, |l| l.auto_width(&k_home));
                    }
                    EdgeKey::Move(step) => {
                        e.prevent_default();
                        nudge(table, &c_arrow, &k_arrow, step);
                    }
                    EdgeKey::Other => {}
                }
            },
        }
    }
}

/// Closest existing test: `every_named_column_has_an_edge_unless_buttons_follow_it` in `header.rs`, which checks where edges stand;
/// this checks the width an edge says, which moved here with the edge.
#[cfg(test)]
mod tests {
    use super::super::columns::{limits, ColumnLayout, MAX_WIDTH};
    use super::super::types::Column;
    use super::edge_now;

    fn cols() -> Vec<Column> {
        vec![
            Column::new("title", "Title").min(150),
            Column::new("views", "Views").min(80),
        ]
    }

    /// The width a screen reader hears is the one the layout gives, not the one on the page before the change.
    #[test]
    fn the_edge_says_the_width_set_else_the_content_width_within_the_limits() {
        let mut l = ColumnLayout::from_defaults(&cols());
        let v = l.view(&cols(), false);
        assert_eq!(
            edge_now(&v.cols[0], 150, Some(263)),
            263,
            "as wide as its content"
        );
        assert_eq!(
            edge_now(&v.cols[0], 150, Some(90)),
            150,
            "never under its minimum"
        );
        assert_eq!(
            edge_now(&v.cols[0], 150, None),
            150,
            "not measured yet: its minimum"
        );
        assert_eq!(edge_now(&v.cols[0], 150, Some(5000)), MAX_WIDTH);
        l.resize("title", 300, 150, None);
        let v = l.view(&cols(), false);
        assert_eq!(
            edge_now(&v.cols[0], 150, Some(263)),
            300,
            "the width a person set wins"
        );
        assert_eq!(limits(150, v.cols[0].width), (150, MAX_WIDTH));
        l.toggle_pin("views", Some(1000));
        let v = l.view(&cols(), false);
        assert_eq!(
            (edge_now(&v.cols[0], 80, None), limits(80, v.cols[0].width)),
            (1000, (80, 1000)),
            "a wide column says the width it kept when it was pinned"
        );
        let resized = |l: &ColumnLayout, width: u32, from: Option<u32>| {
            let mut l = l.clone();
            l.resize("views", width, 80, from);
            l.columns[1].width
        };
        assert_eq!(resized(&l, 1032, None), Some(1000), "wider: no jump back");
        assert_eq!(resized(&l, 968, None), Some(968), "narrower: one step");
        l.resize("views", 900, 80, Some(1000));
        assert_eq!(
            (resized(&l, 1000, Some(1000)), resized(&l, 1000, None)),
            (Some(1000), Some(900)),
            "back in the same drag it follows the pointer; a new change starts at 900"
        );
        // A growing column may be drawn, and so pinned, under its minimum: its edge says so and does not jump to the minimum.
        let mut l = ColumnLayout::from_defaults(&cols());
        l.toggle_pin("views", Some(70));
        let v = l.view(&cols(), false);
        assert_eq!(edge_now(&v.cols[0], 80, None), 70);
        assert_eq!(limits(80, v.cols[0].width).0, 70);
        assert_eq!(resized(&l, 38, None), Some(70), "narrower: not wider");
        assert_eq!(resized(&l, 75, None), Some(75));
    }
}
