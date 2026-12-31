//! The rows a list shows while its data loads: grey bars where the text will be, in the same
//! columns, the same row height and the same pinned checkbox column as the real rows, so nothing
//! moves when the data arrives (web.dev "Cumulative Layout Shift").

use super::columns::View;
use super::header::{cell_class, lines_style, pin_style};
use dioxus::prelude::*;

/// How many skeleton rows are drawn (more than a window shows; the card clips the rest).
const ROWS: usize = 14;

/// The width of the bar at `row`, `col`: a few lengths in turn so the rows do not look stamped.
pub fn bar_width(row: usize, col: usize) -> usize {
    40 + (row * 7 + col * 13) % 45
}

#[component]
pub fn Skeleton(view: View) -> Element {
    let style = lines_style(&view);
    rsx! {
        div { class: "dt-body dt-skeleton", role: "rowgroup", "aria-hidden": "true", "data-testid": "table-loading",
            for row in 0..ROWS {
                div { key: "{row}", class: "dt-row dt-body-row dt-skeleton-row", style: "{style}",
                    if view.selectable {
                        div { class: "dt-cell dt-select pinned", style: "inset-inline-start:0",
                            span { class: "dt-bar dt-bar-box" }
                        }
                    }
                    for (n, col) in view.cols.iter().enumerate() {
                        div { key: "{col.key}", class: cell_class(col), style: pin_style(col),
                            span { class: "dt-bar", style: "width:{bar_width(row, n)}%" }
                        }
                    }
                    if view.filler {
                        div { class: "dt-cell dt-filler" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_have_different_widths_that_fit_the_cell() {
        let widths: Vec<usize> = (0..6).map(|r| bar_width(r, 1)).collect();
        assert!(widths.iter().all(|w| (40..=84).contains(w)));
        assert!(widths.windows(2).all(|p| p[0] != p[1]));
    }
}
