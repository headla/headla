//! The `currency` format (admin half, issue #249): an amount of money with the sign of its currency, in the reader's language.

use crate::i18n::numbers::money_text;
use crate::presentation::shared::{plain_cell, spoken};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;
use headla_core::items::decimal::Decimal;

/// The options of the `currency` format.
#[derive(Default)]
struct Options {
    /// The ISO code of the currency (EUR when not set).
    currency: String,
    /// The places after the point (2 when not set).
    decimals: Option<u64>,
}

headla_wire::json_read!(Options {
    currency: default,
    decimals
});

/// The amount of a cell, with the currency and the places of the format (EUR on two places when the options say nothing), or on `least` places
/// when those are more.
fn amount(c: &Cell, least: u32) -> Option<String> {
    let o: Options = read(&c.f.format_options);
    let code = if o.currency.is_empty() { "EUR" } else { &o.currency };
    let places = o.decimals.map_or(2, |d| d.min(4) as u32);
    money_text(c.v, code, places.max(least), c.env)
}

/// The cell of the `amount`.
fn drawn(c: &Cell, least: u32) -> Element {
    match amount(c, least) {
        Some(t) => rsx! { span { class: "num", "{t}" } },
        None => plain_cell(c),
    }
}

headla_core::registry_entry! {
    /// The view of the `currency` format.
    Currency: "currency"
}

impl FormatView for Currency {
    fn cell(&self, c: &Cell) -> Element {
        drawn(c, 0)
    }

    fn exact(&self, c: &Cell) -> Element {
        drawn(c, Decimal::of_value(c.v).map_or(0, |d| d.scale()))
    }

    fn title(&self, c: &Cell) -> String {
        amount(c, 0).unwrap_or_else(|| spoken(c))
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("currency", "float", serde_json::json!(1840.5)).options(serde_json::json!({"currency": "EUR", "decimals": 2}))
    }
}
