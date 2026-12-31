//! The `formatted-date` format (admin half): the date, the time or both in the reader's language.

use crate::i18n::dates::{formatted, Style};
use crate::presentation::shared::cells::{date_cell, date_title};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;

/// The options of the `formatted-date` format.
#[derive(Default)]
struct Options {
    /// The layout of the date (a name of `Style`).
    style: String,
}

headla_wire::json_read!(Options { style: default });

headla_core::registry_entry! {
    /// The view of the `formatted-date` format.
    FormattedDate: "formatted-date"
}

impl FormatView for FormattedDate {
    fn cell(&self, c: &Cell) -> Element {
        let style = Style::from_name(&read::<Options>(&c.f.format_options).style);
        date_cell(c, |s| formatted(s, style, c.env))
    }

    fn title(&self, c: &Cell) -> String {
        date_title(c)
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("formatted-date", "dateTime", serde_json::json!("2026-01-31T09:30:00+00:00"))
    }
}
