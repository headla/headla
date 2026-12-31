//! The rows of the item form on a wide window: two fields side by side, a wide field (long text, rich text) on a row of its own. A help
//! text stands under its box (issue #95), so both labels of a row are on one line and both boxes start at the same height. The form shows
//! the fields the person may use there (`shown`, issue #577).

use super::live::{self, Live};
use super::{lock, sections};
use crate::app::state::{CollectionInfo, FieldInfo};
use crate::i18n::t;
use crate::presentation::controls::is_wide;

/// The fields the form of a new item (`new`) or a saved one shows, in order: not the ones Headla fills in, and only those the person
/// may use there (`FieldRights::in_form`), so a field the person may write and not read is shown. A collection whose keys the person gives
/// (issue #509) shows the key first: a needed input on a new item, read only on a saved one (a key never changes).
pub fn shown(info: &CollectionInfo, new: bool) -> Vec<FieldInfo> {
    let shows_key = key_given(info);
    info.fields
        .iter()
        .filter(|f| (!f.automatic() || (shows_key && f.primary)) && f.rights.in_form(new))
        .map(|f| {
            if f.primary {
                key_field(f, new)
            } else {
                f.clone()
            }
        })
        .collect()
}

/// The fields of `of`, all of `info` or some of them, as the form draws them now: those `live` hides are left out, and the others say what
/// a rule or the person's rights make of them.
pub fn drawn(
    info: &CollectionInfo,
    of: &CollectionInfo,
    live: &Live,
    (new, read_only): (bool, bool),
) -> Vec<FieldInfo> {
    let shown: Vec<FieldInfo> = shown(of, new)
        .into_iter()
        .filter(|f| !live.hidden.contains(&f.field))
        .map(|f| live::adjust(f, live, info))
        .collect();
    // A heading on a field the form does not show, or a rule hides, moves to the next field that is shown (issue #284).
    sections::carry_headings(&of.fields, &shown)
        .iter()
        .map(|f| lock::for_form(f, new, read_only))
        .collect()
}

/// Does the field take a whole row of the form: the width the data model names (issue #284), else what its control needs (long text,
/// rich text and code), or the key of a collection whose keys the person gives, so its rule stands on a row of its own and never
/// pushes the field beside it down?
pub fn wide(f: &FieldInfo) -> bool {
    f.primary
        || f.width
            .map_or_else(|| is_wide(&f.control), |w| w == headla_core::Width::Full)
}

/// The class of a field's place in the grid of the form: the key has a row of its own at the width of one column (`own-row`), so its box is
/// as wide as a text input beside it would be; a wide control fills the row (`span-2`); any other field fills one column.
pub fn grid_class(f: &FieldInfo) -> &'static str {
    if f.primary {
        "own-row"
    } else if wide(f) {
        "span-2"
    } else {
        ""
    }
}

/// Does the person give the key of each new item of the collection (the `text` ID type, issue #509)?
pub fn key_given(info: &CollectionInfo) -> bool {
    headla_core::model::id_types::of(&info.id_type).given_by_person()
}

/// The key the person typed for a new item of a collection whose keys they give, as the save sends it; None otherwise (a saved key never
/// changes, and Headla makes the keys of other collections).
pub fn typed_key(
    info: &CollectionInfo,
    form: &std::collections::HashMap<String, String>,
    new: bool,
) -> Option<serde_json::Value> {
    let key = form.get("id").map(|k| k.trim()).filter(|k| !k.is_empty())?;
    (new && key_given(info)).then(|| serde_json::Value::from(key))
}

/// The key field: on a new item a needed input with the rule of a key as its help, on a saved item its value, read only.
fn key_field(f: &FieldInfo, new: bool) -> FieldInfo {
    let mut key = FieldInfo {
        readonly: !new,
        required: new,
        label: t!("items-item-key-label"),
        help_text: if new {
            t!("items-item-key-help")
        } else {
            t!("items-item-key-fixed")
        },
        ..f.clone()
    };
    if new {
        key.control_options = serde_json::json!({"placeholder": t!("items-item-key-placeholder")});
    }
    key
}

/// The shown fields in their two areas, each in the order of the data model: the writing column (`main`) and the details rail (`details`). A
/// field is in the area it names (`FieldInfo::place`, issue #495); the order inside an area is the order of the data model.
pub fn by_place(fields: Vec<FieldInfo>) -> (Vec<FieldInfo>, Vec<FieldInfo>) {
    fields
        .into_iter()
        .partition(|f| f.place == headla_core::Place::Main)
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
