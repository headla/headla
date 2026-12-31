//! The order of the columns of a table is a sortable list (issue #490): the same code that puts the rows of the data model in order.

use super::columns::View;
use super::resize::header_id;
use super::table_state::Table;
use super::types::Column;
use crate::components::{use_sortable, Axis, Config, Dropped, Sortable};
use dioxus::prelude::*;

/// The sortable list of the columns shown: a column dropped on a new place takes the place the column there had in the layout.
pub fn column_order(table: Table, columns: &[Column], view: &View) -> Sortable {
    let ids: Vec<String> = view.cols.iter().map(|c| c.key.clone()).collect();
    let (columns, targets) = (columns.to_vec(), ids.clone());
    use_sortable(Config {
        labels: view.cols.iter().map(|c| c.label.clone()).collect(),
        prefix: header_id(&table.list.read(), ""),
        ids,
        axis: Axis::Horizontal,
        locked: 0,
        on_drop: EventHandler::new(move |d: Dropped| {
            if let Some(onto) = targets.get(d.to) {
                table.change(&columns, |l| l.drop_on(&d.id, onto));
            }
        }),
    })
}
