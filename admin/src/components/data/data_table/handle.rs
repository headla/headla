//! The column of the handles (issue #490): when the rows are put in order by hand, the first column of the grid holds the handle of each
//! row, so that the names of the first column start where their heading starts, and on a phone the handle sits at the card's edge.

use super::table_state::Table;
use crate::components::{icons, SortHandle, Sortable};
use crate::i18n::t;
use dioxus::prelude::*;

/// The heading of the column: nothing to see, a name for a screen reader.
#[component]
pub fn HandleHead() -> Element {
    rsx! {
        div { class: "dt-cell dt-handle-cell dt-handle-head pinned", role: "columnheader", style: "inset-inline-start:0",
            span { class: "sr-only", {t!("components-sortable-column")} }
        }
    }
}

/// The handle of one row. A row that never moves (the key field) shows a lock that says so; a list sorted by a column shows the handle off.
#[component]
pub fn HandleCell(table: Table, sortable: Sortable, id: String) -> Element {
    let sorted = table.sort_param().is_some();
    let locked = sortable
        .cfg
        .ids
        .iter()
        .position(|i| *i == id)
        .is_some_and(|at| at < sortable.cfg.locked);
    // On a phone the drawn handle starts where the content of the card starts (issue #1168). The mark follows the window.
    let wide = crate::platform::media::use_min_width(601);
    let mark = (!locked && !*wide.read()).then_some("^.dt .dt-toolbar");
    rsx! {
        div { class: "dt-cell dt-select dt-handle-cell pinned", role: "gridcell", style: "inset-inline-start:0", "data-align-ink": mark,
            if locked {
                span { class: "sort-handle sort-locked", title: t!("components-sortable-locked"), "data-testid": "sort-locked-{id}",
                    role: "img", "aria-label": t!("components-sortable-locked"), {icons::icon("lock", 16)} }
            } else {
                SortHandle { sortable: sortable.clone(), id: id.clone(), disabled: sorted, testid: "sort-handle-{id}" }
            }
        }
    }
}
