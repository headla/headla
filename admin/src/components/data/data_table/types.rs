//! What a page hands to the data table: columns, rows, bulk actions and paging.

use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

/// A column the table can show.
#[derive(Clone, PartialEq, Debug)]
pub struct Column {
    /// The sort key sent to the API, and the column's id in saved settings.
    pub key: String,
    pub label: String,
    pub sortable: bool,
    /// Width in pixels: the narrowest the column gets, and its width until the
    /// user drags it (a column that does not grow stays exactly this wide).
    pub min: u32,
    /// Takes its share of the free space (titles, names, text); the other
    /// columns keep their width and the table scrolls sideways when it is short.
    pub grow: bool,
    /// Shown until the user hides it.
    pub visible: bool,
    /// A column of numbers: header and cells are right-aligned, so the digits line up.
    pub numeric: bool,
    /// Not drawn on a phone (its row's second lines say what it holds, as the Activity list does, issue 409). The phone's grid leaves
    /// it out, so nothing scrolls under the pinned preview button (issue #380).
    pub hidden_on_phone: bool,
    /// The page can filter by this column: the heading menu then offers "Filter by this column" (issue #513).
    pub filterable: bool,
    /// The text size `min` is for, in percent of the default ([`Column::at`]).
    pub percent: u32,
}

impl Column {
    pub fn new(key: &str, label: &str) -> Column {
        Column {
            key: key.into(),
            label: label.into(),
            sortable: false,
            min: 100,
            grow: false,
            visible: true,
            numeric: false,
            hidden_on_phone: false,
            filterable: false,
            percent: 100,
        }
    }

    /// The column at a text size of `percent` of the default (issue #269): the pages write their minimums for the default size, and the
    /// words in the cells grow with the text, so the table asks every column for its width at the size the person chose.
    pub fn at(mut self, percent: u32) -> Column {
        self.percent = percent;
        self.min = self.scaled(self.min);
        self
    }

    /// `px` of the default text size, at the text size of this column.
    pub fn scaled(&self, px: u32) -> u32 {
        (px * self.percent).div_ceil(100)
    }

    pub fn filterable(mut self) -> Column {
        self.filterable = true;
        self
    }

    pub fn sortable(mut self) -> Column {
        self.sortable = true;
        self
    }

    pub fn numeric(mut self) -> Column {
        self.numeric = true;
        self
    }

    pub fn hidden(mut self) -> Column {
        self.visible = false;
        self
    }

    pub fn hidden_on_phone(mut self) -> Column {
        self.hidden_on_phone = true;
        self
    }

    /// Not drawn at all on a phone's window (its second lines say it); on a wide window only where the card is narrow (issue #465).
    pub fn second_line(self, phone: bool) -> Column {
        if phone {
            self.hidden()
        } else {
            self.hidden_on_phone()
        }
    }

    pub fn min(mut self, width: u32) -> Column {
        self.min = width;
        self
    }

    pub fn grow(mut self) -> Column {
        self.grow = true;
        self
    }
}

/// One changed field of a row, for the right panel: the value before and after.
#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    pub field: String,
    /// What the panel calls the field, when it is not the words of `field` itself (a field of Headla's own collections, issue #1740).
    pub name: Option<String>,
    pub before: String,
    pub after: String,
    /// Bookkeeping Headla keeps itself (dates and users of the last change);
    /// the panel lists these last, folded away.
    pub system: bool,
    /// The field is named by a word of the admin (a translated label such as "Name"), not by a key the data stores: the panel
    /// writes it as text, not in the code face. Set where the change is made, since a word in Arabic has no capital to tell.
    pub label: bool,
    /// The entry has no "before" side at all (a new entry): the panel shows only the value after.
    pub fresh: bool,
}

/// One row: what to draw in each column, and what the right panel shows for it.
#[derive(Clone, PartialEq)]
pub struct Row {
    pub id: String,
    /// One cell per column, in the order of the `columns` given to the table.
    pub cells: Vec<Element>,
    /// The same cells as plain text (tooltips and CSV export).
    pub text: Vec<String>,
    /// The row's name in the right panel.
    pub title: String,
    /// The row's values in the right panel.
    pub details: Vec<(String, String)>,
    /// How each of the `details` looks in the format of its field (a badge, a date as the table writes it), in the same order; empty: the text.
    pub shown: Vec<Element>,
    /// The page that opens the row, if there is one.
    pub open: Option<Route>,
    /// Changed fields (an activity entry), before and after.
    pub changes: Vec<Change>,
}

/// An action offered when rows are selected.
#[derive(Clone, PartialEq, Debug)]
pub struct BulkAction {
    pub key: String,
    pub label: String,
    pub danger: bool,
}

impl BulkAction {
    pub fn new(key: &str, label: &str) -> BulkAction {
        BulkAction {
            key: key.into(),
            label: label.into(),
            danger: false,
        }
    }

    pub fn danger(mut self) -> BulkAction {
        self.danger = true;
        self
    }
}

/// Server-side paging: the page shown, how many rows exist, and what changes it.
#[derive(Clone, PartialEq)]
pub struct Paging {
    pub page: usize,
    pub size: usize,
    pub total: usize,
    pub on_page: EventHandler<usize>,
    pub on_size: EventHandler<usize>,
}

/// Row height.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Default,
    Comfortable,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Default, Density::Comfortable];

    pub fn label(self) -> String {
        match self {
            Density::Compact => t!("components-data-table-compact"),
            Density::Default => t!("components-data-table-default"),
            Density::Comfortable => t!("components-data-table-comfortable"),
        }
    }

    /// The CSS class and test id suffix.
    pub fn name(self) -> &'static str {
        match self {
            Density::Compact => "compact",
            Density::Default => "default",
            Density::Comfortable => "comfortable",
        }
    }
}
