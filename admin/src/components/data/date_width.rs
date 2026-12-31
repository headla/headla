//! The width of a date column (issue #981). A date is written in the language of the reader ("Dec 20, 2026", "20 سبتمبر 2026"), so its width changes
//! with the language: no column fixes it in pixels. [`date_width`] writes the widest dates of the language (a two-digit day, each month's
//! name) and returns the width the longest needs, with the cell's padding.

use super::text_width::{widest, DATE};
use crate::i18n::{dates, dates::Style, env};

/// The padding of the first cell of a row (16 px and 12 px) or of the last (12 px and 16 px); one between them has 4 px to spare. The browser
/// measures the date itself (`text_width.rs`), so more would only take the room of the name column.
const CELL_PX: f64 = 16.0 + 12.0;

/// A date column is never narrower than its heading's word ("Last used"), sort arrow and menu button (issue #513).
const HEADING_PX: u32 = 124;

/// A day of month `month` with two digits everywhere (a two-digit day, the last minute of the clock) as `style` writes it. A date in a cell has
/// figures of one width (`.dt-cell .num`), so every such day of the month is as wide.
fn widest_in(month: u32, style: Style) -> Option<String> {
    let iso = format!("2026-{month:02}-28T23:59:00+00:00");
    match style {
        Style::DateTime => dates::time(&iso, &env()),
        _ => dates::formatted(&iso, style, &env()),
    }
}

/// The room the widest date `style` writes in the reader's language takes in its cell, whatever its heading needs.
fn date_room(style: Style) -> f64 {
    let dates: Vec<String> = (1..=12).filter_map(|m| widest_in(m, style)).collect();
    widest(&dates, DATE) + CELL_PX
}

/// The width a column needs for the widest date `style` writes in the reader's language, never cut.
pub fn date_width(style: Style) -> u32 {
    (date_room(style).ceil() as u32).max(HEADING_PX)
}

#[cfg(test)]
#[path = "date_width_tests.rs"]
mod tests;
