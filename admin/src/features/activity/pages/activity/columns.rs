//! The activity table's columns: When and Action are the ones a phone draws (the rest is in the second lines of the When cell, issue 409).

use crate::components::data_table::Column;
use crate::components::{badge_width, date_width};
use crate::i18n::{dates::Style, t};
use headla_core::ACTIONS;

/// The columns of the table. The When column is as wide as the widest time the language writes, on one line, never cut off (issues #409, #512, #981). The Action column is as wide as the chips it shows (`actions`, the codes of the rows on the page), so the
/// spare width goes to Item and By; with no rows it is as wide as the longest action (issue #262).
pub fn columns(actions: &[String]) -> Vec<Column> {
    let codes: Vec<&str> = if actions.is_empty() {
        ACTIONS.to_vec()
    } else {
        actions.iter().map(String::as_str).collect()
    };
    vec![
        // It takes no spare width: a growing column may shrink to two thirds of a minimum over 160 px, and a moment with its zone
        // ("Dec 23, 2026 at 03:18 UTC") is wider than that, so it would be cut (review of issue #109). The spare width goes to By.
        Column::new("timestamp", &t!("activity-activity-when"))
            .sortable()
            .min(date_width(Style::DateTime)),
        Column::new("action", &t!("activity-activity-action"))
            .sortable()
            .min(badge_width(&codes)),
        Column::new("collection", &t!("common-collection"))
            .sortable()
            // The header "Collection" with its sort arrows and its menu button, whole (reviews of issue #109: 128 px cut it).
            .min(152)
            .hidden_on_phone(),
        // An item is a short id or title, cut with its tooltip when long; the spare width goes to By, so By keeps a whole name and sits
        // next to the item (review of issue #109: "Admin User" was cut to "Adn").
        Column::new("item", &t!("activity-activity-item"))
            .sortable()
            // The header "Item" with its sort arrow and menu button, whole (96 px hid the button at 1280 px).
            .min(112)
            .hidden_on_phone(),
        Column::new("user", &t!("activity-activity-by"))
            .sortable()
            .min(120)
            .grow()
            .hidden_on_phone(),
        // The address starts hidden (the panel shows it; the Columns menu brings it back), so the list fits its card.
        Column::new("ip_address", &t!("activity-activity-ip-address"))
            .min(120)
            .hidden()
            .hidden_on_phone(),
    ]
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;
