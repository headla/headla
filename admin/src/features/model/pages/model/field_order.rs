//! The fields of a collection in the order a person drags them into (issue #490): the sortable list of the fields card, what its drop
//! does, and the order that is shown from the drop until the server has answered.

use super::actions::move_field;
use super::field_editor::FieldDraft;
use crate::app::state::{AppState, CollectionInfo, FieldInfo, Rights};
use crate::components::data_table::{row_id, Table};
use crate::components::{use_sortable, Axis, Config, Dropped, Sortable};
use dioxus::prelude::*;

/// The collection and the order its fields are in, for the buttons that move a field.
#[derive(Clone, PartialEq)]
pub struct Order {
    pub collection: String,
    pub fields: Vec<String>,
}

/// What the buttons of a row change: the field dialog, its error, the question before a delete, the order just dropped, and the rights on
/// the data model.
#[derive(Clone, Copy, PartialEq)]
pub struct Hands {
    pub draft: Signal<Option<FieldDraft>>,
    pub error: Signal<String>,
    pub confirm: Signal<Option<String>>,
    pub pending: Signal<Option<Vec<String>>>,
    pub rights: Rights,
}

/// The fields in the order shown: the order just dropped, kept until the server has answered (a refused save puts the stored order
/// back), else the stored one.
pub fn shown(info: &CollectionInfo, pending: Option<&Vec<String>>) -> Vec<FieldInfo> {
    let mut fields = info.fields.clone();
    if let Some(order) = pending {
        let at = |f: &FieldInfo| {
            order
                .iter()
                .position(|n| *n == f.field)
                .unwrap_or(usize::MAX)
        };
        fields.sort_by_key(at);
    }
    fields
}

/// The sortable list of the fields shown: the key field stays first, and the names are what a screen reader is told.
pub fn use_field_sortable(
    fields: &[FieldInfo],
    collection: &str,
    table: Table,
    pending: Signal<Option<Vec<String>>>,
) -> Sortable {
    let st = use_context::<AppState>();
    let collection = collection.to_string();
    use_sortable(Config {
        ids: fields.iter().map(|f| f.field.clone()).collect(),
        labels: fields.iter().map(FieldInfo::title).collect(),
        prefix: row_id(&table.list.read(), ""),
        axis: Axis::Vertical,
        locked: fields.iter().take_while(|f| f.primary).count(),
        on_drop: EventHandler::new(move |d: Dropped| {
            move_field(st, collection.clone(), d.order, pending)
        }),
    })
}
