//! What a list takes from the app around it: the row the right panel shows, the key its settings are remembered under, and the text size. The app
//! provides one [`TableHost`]; a list asks for it. Without one (a unit test, the gallery) the panel row goes nowhere and the settings
//! are kept for no one in particular.

use super::types::{Change, Column, Row};
use crate::router::Route;
use dioxus::prelude::*;

/// The row a list has selected, shown in the right panel. A page about one thing (a role, the settings) draws its own panel view
/// instead (`app/shell/aside/panels`, issue #351).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ActiveRow {
    /// The row's id, to find its element again (the focus goes back to it when the panel closes).
    pub id: String,
    /// The list is in the panel itself (an item's history): closing the row shows the panel's own view again and leaves the panel open.
    pub inline: bool,
    /// What the row is called ("Getting started with headless content").
    pub title: String,
    /// The row's values as (label, text) pairs.
    pub details: Vec<(String, String)>,
    /// How each of the `details` looks in the format of its field, in the same order; empty: the text.
    pub shown: Vec<Element>,
    /// The page that opens the row, if it has one.
    pub open: Option<Route>,
    /// Changed fields, before and after (an activity entry).
    pub changes: Vec<Change>,
}

impl From<&Row> for ActiveRow {
    /// The row of a list as the right panel shows it.
    fn from(row: &Row) -> Self {
        ActiveRow {
            id: row.id.clone(),
            inline: false,
            title: row.title.clone(),
            details: row.details.clone(),
            shown: row.shown.clone(),
            open: row.open.clone(),
            changes: row.changes.clone(),
        }
    }
}

/// The app's side of a list.
#[derive(Clone, Copy)]
pub struct TableHost {
    /// The row the right panel shows.
    pub active: Signal<Option<ActiveRow>>,
    /// The key a setting called `name` is kept under for the person signed in.
    pub storage_key: Callback<String, String>,
    /// How large the text is, in percent of the default size: the columns are as wide as their words need at it (issue #269).
    pub text_percent: Memo<u32>,
}

/// The columns a page gives a list, for the text size of the person, and that size in percent of the default (100 without a host). It is
/// the one place where the widths the pages wrote follow the text size (issue #269).
pub fn use_columns(columns: &[Column]) -> (Vec<Column>, u32) {
    let percent = use_table_host().map_or(100, |h| (h.text_percent)());
    let sized = columns.iter().map(|c| c.clone().at(percent)).collect();
    (sized, percent)
}

/// The host the app provided, if any.
pub fn use_table_host() -> Option<TableHost> {
    try_use_context::<TableHost>()
}
