//! The tooltip of a table cell. A cell shows one only when it has something to add: its text is
//! cut off, or the text it was given (the full time with its zone, say) is not what the cell
//! shows. A cell that shows everything has no tooltip, and a tooltip never covers the next row.
//!
//! WCAG 2.2 SC 1.4.13 "Content on Hover or Focus": the tooltip can be dismissed without moving the
//! pointer (Escape), the pointer can move onto it without it going away, and it stays until the
//! pointer has left both the cell and the tooltip, or Escape is pressed. It is drawn by the shared
//! popover layer, above the cell when there is room.

use super::table_state::Table;
use crate::components::{rect_of, Rect, Tooltip};
use crate::platform::keys::{use_window_keys, KeyPress};
use crate::platform::measure::{is_cut_off, shown_text};
use dioxus::prelude::*;
use std::time::Duration;

/// How long the tooltip waits after the pointer left, so the pointer can reach it.
const LINGER: Duration = Duration::from_millis(160);

/// Up to this window width (a phone) cells show no tooltip.
const PHONE: u32 = 600;

/// The tooltip being shown: which cell, what it says and where the cell is.
#[derive(Clone, PartialEq, Debug)]
pub struct Tip {
    pub cell: String,
    pub text: String,
    pub anchor: Rect,
}

/// Count one more coming or going of the pointer; gives the new count.
fn bump(mut generation: Signal<u32>) -> u32 {
    let next = generation.peek().wrapping_add(1);
    generation.set(next);
    next
}

/// The id of a cell element.
pub fn cell_id(row: &str, key: &str) -> String {
    format!("{row}-c-{key}")
}

/// Does a cell that shows `shown` have something to add by saying `text`: the text is cut off, or it is not what the cell shows?
fn adds(text: &str, shown: &str, cut_off: bool) -> bool {
    !text.trim().is_empty() && (cut_off || !shown.trim().eq_ignore_ascii_case(text.trim()))
}

/// Should the cell `id` have a tooltip saying `text`?
fn wanted(id: &str, text: &str) -> bool {
    shown_text(id).is_some_and(|shown| adds(text, &shown, is_cut_off(id)))
}

/// The pointer is on a cell: show its tooltip when it has something to add.
pub fn show(table: Table, id: &str, text: &str) {
    let mut tip = table.tip;
    bump(table.tip_generation);
    // A phone has no pointer that rests: a cell's second line says what a tooltip would, and a tap must not leave one over the next row
    // (issue #342).
    if crate::platform::media::window_width() <= PHONE || !wanted(id, text) {
        tip.set(None);
        return;
    }
    if let Some(anchor) = rect_of(id) {
        let next = Tip {
            cell: id.to_string(),
            text: text.to_string(),
            anchor,
        };
        if tip.peek().as_ref() != Some(&next) {
            tip.set(Some(next));
        }
    }
}

/// The tooltip that is shown now (nothing when there is none); Escape closes it.
#[component]
pub fn CellTip(table: Table) -> Element {
    use_escape(table);
    let shown = table.tip.read().clone();
    let Some(t) = shown else { return rsx! {} };
    rsx! {
        // A list of one, so that the key makes a new tooltip for each cell, which is measured and placed anew (see `IconTips`).
        for t in [t] {
            Tooltip {
                key: "{t.cell}",
                id: "tip-{table.list}",
                text: t.text.clone(),
                anchor: t.anchor,
                on_enter: move |_| keep(table),
                on_leave: move |_| hide_soon(table),
            }
        }
    }
}

/// Close the tooltip at once (Escape, scrolling, a click).
pub fn hide(table: Table) {
    let mut tip = table.tip;
    bump(table.tip_generation);
    if tip.peek().is_some() {
        tip.set(None);
    }
}

/// The pointer left: close the tooltip after a moment unless the pointer comes back, or onto it. The table may have left the page by
/// then (its signals are dropped): the close then does nothing, where a plain read would panic.
pub fn hide_soon(table: Table) {
    let (mut tip, generation) = (table.tip, table.tip_generation);
    let mine = bump(generation);
    spawn(async move {
        gloo_timers::future::sleep(LINGER).await;
        let wanted = close_if_current(generation.try_peek().ok().map(|g| *g), mine)
            && tip.try_peek().is_ok_and(|open| open.is_some());
        if let (true, Ok(mut open)) = (wanted, tip.try_write()) {
            *open = None;
        }
    });
}

/// Whether the delayed close is still wanted: the table is on the page (`now` is its count) and no coming or going came since `mine`.
fn close_if_current(now: Option<u32>, mine: u32) -> bool {
    now == Some(mine)
}

/// The pointer is on the tooltip: keep it.
pub fn keep(table: Table) {
    bump(table.tip_generation);
}

/// Escape closes the tooltip wherever the keyboard focus is (a window-level listener, removed
/// when the table goes away).
fn use_escape(table: Table) {
    use_window_keys(move || {
        move |press: &KeyPress| {
            if press.key == "Escape" && table.tip.peek().is_some() {
                hide(table);
            }
            false
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{adds, close_if_current};

    // Closest test: the one below is the only test of this file; it is about what a tooltip says, this one about the delayed close.
    #[test]
    fn the_delayed_close_stops_when_the_table_is_gone_or_the_pointer_came_back() {
        assert!(close_if_current(Some(4), 4));
        assert!(!close_if_current(Some(5), 4), "the pointer came back");
        assert!(!close_if_current(None, 4), "the table left the page");
    }

    #[test]
    fn a_cell_has_a_tooltip_only_when_it_has_something_to_add() {
        assert!(adds("The full text", "The full…", true), "cut off");
        assert!(
            adds("25 Nov 2026 at 09:17 UTC", "25 Nov 2026", false),
            "says more than the cell"
        );
        assert!(!adds("Mara", "mara", false), "the same words in other case");
        assert!(
            !adds(" Mara ", "Mara", false),
            "the same words with spaces around"
        );
        assert!(!adds("", "Mara", true), "nothing to say");
        assert!(!adds("  ", "Mara", true));
    }
}
