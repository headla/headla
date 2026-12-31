//! The props of [`DataTable`](super::DataTable).

use super::table_state::Table;
use super::types::{BulkAction, Column, Paging, Row};
use crate::components::Sortable;
use crate::i18n::t;
use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub struct DataTableProps {
    pub table: Table,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    #[props(default)]
    pub loading: bool,
    /// Fill the page's height and scroll inside (else the list is as tall as its rows, up to a limit).
    #[props(default = true)]
    pub fill: bool,
    #[props(default)]
    pub selectable: bool,
    /// The ids of rows that cannot be selected (issue #1113): they have no box, and the header box and "select all" leave them out.
    #[props(default)]
    pub closed: Vec<String>,
    /// On a phone each row is a card of labelled lines, as a list whose rows open a page is, also when its rows have no page (the API
    /// tokens, issue #546 review): no column is cut off at the card's edge.
    #[props(default)]
    pub stack: bool,
    /// When the card is narrower than the columns need (the right panel is open), the columns with a second line fold into it, as on a
    /// phone, so the table never scrolls sideways (issue #465). The columns' own widths decide, not the window.
    #[props(default)]
    pub fold: bool,
    /// A click on a row opens the right panel with its details (off for
    /// lists whose rows lead to another page).
    #[props(default = true)]
    pub open_panel: bool,
    /// A row that has a page opens it with a click (Enter on it too), and is a real link; the right panel is a quick look that the preview
    /// button at the end of the row and the Space key open. Off for a list whose rows are log entries: there the panel is the point.
    #[props(default = true)]
    pub direct: bool,
    /// The rows are put in order by hand (issue #490): the page makes it with `use_sortable` for its rows, and draws a `SortHandle` in
    /// a cell of each row. The table draws the held row, the drop line and the words a screen reader is told, and a long press on a row
    /// picks it up on a phone.
    #[props(default)]
    pub sortable: Option<Sortable>,
    /// The heading menu's "Filter by this column" (issue #513): told the column's key; offered for the columns marked `filterable`.
    #[props(default)]
    pub on_filter: Option<EventHandler<String>>,
    #[props(default)]
    pub bulk: Vec<BulkAction>,
    #[props(default)]
    pub on_bulk: EventHandler<(String, Vec<String>)>,
    /// How to select every row that matches, not only the page (offered after the page is selected); None: not offered.
    #[props(default)]
    pub on_select_all: Option<EventHandler<()>>,
    #[props(default)]
    pub on_open: EventHandler<String>,
    #[props(default)]
    pub on_active: EventHandler<String>,
    #[props(default)]
    pub paging: Option<Paging>,
    /// How many rows exist (default: the rows given).
    #[props(default)]
    pub total: Option<usize>,
    #[props(default = "item".to_string())]
    pub noun: String,
    #[props(default = "items".to_string())]
    pub nouns: String,
    #[props(default = t!("components-data-table-nothing-here-yet").to_string())]
    pub empty: String,
    #[props(default = "table".to_string())]
    pub testid: String,
    #[props(default = "row".to_string())]
    pub row_testid: String,
    #[props(default = VNode::empty())]
    pub toolbar: Element,
    /// Nothing narrows the list (no search typed, no filter): an empty list then has nothing to search, so it shows only its message, without
    /// the toolbar and the header (issue #341). A page that cannot say leaves it false and keeps both.
    #[props(default)]
    pub blank: bool,
    /// What is offered under the message of an empty table (a button that clears the filters, say).
    #[props(default = VNode::empty())]
    pub empty_action: Element,
}
