//! One field of a collection: its options, its JSON form and parsing it from a payload.

use super::FieldType;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Values Headla fills in itself.
pub const AUTO_KINDS: [&str; 5] = [
    "date-created",
    "date-updated",
    "user-created",
    "user-updated",
    "uuid",
];

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Field {
    pub field: String,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// The name the admin shows; None: the key written as words.
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub readonly: bool,
    #[serde(default)]
    pub hidden: bool,
    /// Does the search box of the list look in this field (issue #105)? On for what a person reads; off for a hidden field and for JSON.
    #[serde(default = "yes")]
    pub searchable: bool,
    /// Is a long text also found by its words, in the search language of its collection, through a full-text index (issue #293)? Off by
    /// default: the index costs space and writes, so a collection pays for it only where it is wanted. Only a type found by its words has it.
    #[serde(default)]
    pub full_text: bool,
    #[serde(default, alias = "is_unique")]
    pub unique: bool,
    /// An index on this field alone (issue #222): lists that filter or sort by it get faster.
    #[serde(default, alias = "is_indexed")]
    pub index: bool,
    #[serde(default)]
    pub default_value: Value,
    #[serde(default, deserialize_with = "null_as_empty")]
    pub choices: Vec<String>,
    #[serde(default)]
    pub related_collection: Option<String>,
    /// What happens to the link when the target is deleted; None: the rule of the relation kind.
    #[serde(default)]
    pub on_delete: Option<crate::model::relations::DeleteRule>,
    /// A one-to-many: the field of `related_collection` that holds the key of the item. A many-to-many: the field
    /// of the junction collection that holds the key of the related item.
    #[serde(default)]
    pub related_field: Option<String>,
    /// A many-to-many: the collection that holds one row for each link.
    #[serde(default)]
    pub junction_collection: Option<String>,
    /// A many-to-many: the field of the junction collection that holds the key of the item.
    #[serde(default)]
    pub junction_field: Option<String>,
    /// One of [`AUTO_KINDS`] when Headla fills the value in.
    #[serde(default)]
    pub kind: Option<String>,
    /// Shown under the input in the admin.
    #[serde(default, deserialize_with = "null_as_default")]
    pub help_text: String,
    /// The id of the control that edits the value (in the control registry); None: the one the data type
    /// gives (`Field::effective_control`).
    #[serde(default)]
    pub control: Option<String>,
    /// Where the item form puts the field (issue #495); None: the place of its control (`Field::effective_place`).
    #[serde(default)]
    pub place: Option<crate::presentation::Place>,
    /// How much of a row of the item form the field takes (issue #284); None: as its control needs (the whole row for long text, half otherwise).
    #[serde(default)]
    pub width: Option<crate::presentation::Width>,
    /// A heading that starts a section of the item form at this field; the section runs to the next field with a heading (issue #284).
    #[serde(default)]
    pub section: Option<String>,
    /// Does the section this field's heading starts fold (a group a person may close)? Only with a heading.
    #[serde(default)]
    pub collapsible: bool,
    /// The options of the control, as checked and normalised by `check_field` (null: none).
    #[serde(default)]
    pub control_options: Value,
    /// The id of the format that shows the value in tables and pickers (in the format registry); None: the
    /// one the type gives.
    #[serde(default)]
    pub format: Option<String>,
    /// The options of the format (null: none).
    #[serde(default)]
    pub format_options: Value,
    /// For a relation to a collection: the kind of key that collection holds (its ID type, see `Snapshot::link_keys`). None: a
    /// number, which is what every collection had before ID types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related_key: Option<super::id_types::KeyKind>,
    /// A formula that works the value out from other fields of the item (issue #95); None: the value is typed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// The form rules of this field (issue #95): what other fields' values do to it.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "null_as_rules"
    )]
    pub rules: Vec<crate::items::rules::Rule>,
}

/// Give each relation field the kind of key of the collection it points at (`kind_of` answers it; a collection it does not know
/// keeps none, a number).
pub fn set_link_keys(
    fields: &mut [Field],
    kind_of: &dyn Fn(&str) -> Option<super::id_types::KeyKind>,
) {
    for f in fields {
        f.related_key = f.related_collection.as_deref().and_then(kind_of);
    }
}

fn yes() -> bool {
    true
}

fn null_as_empty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(Option::<Vec<String>>::deserialize(d)?.unwrap_or_default())
}

fn null_as_rules<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<crate::items::rules::Rule>, D::Error> {
    Ok(Option::<Vec<crate::items::rules::Rule>>::deserialize(d)?.unwrap_or_default())
}

fn null_as_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

impl Field {
    pub fn new(name: &str, kind: FieldType) -> Self {
        Field {
            field: name.to_string(),
            field_type: kind,
            label: None,
            required: false,
            readonly: false,
            hidden: false,
            searchable: kind != super::types::json::TYPE,
            full_text: false,
            unique: false,
            index: false,
            default_value: Value::Null,
            choices: vec![],
            related_collection: None,
            on_delete: None,
            related_field: None,
            junction_collection: None,
            junction_field: None,
            kind: None,
            help_text: String::new(),
            control: None,
            place: None,
            width: None,
            section: None,
            collapsible: false,
            control_options: Value::Null,
            format: None,
            format_options: Value::Null,
            related_key: None,
            formula: None,
            rules: vec![],
        }
    }
    /// The primary key of a collection with the ID type `id_type`: the `id` field, typed as the key (a number, a UUID, or a short
    /// text the person gives when the item is made, issue #509).
    pub fn primary_key_for(id_type: &str) -> Self {
        let spec = super::id_types::of(id_type);
        let mut f = Self::primary_key();
        f.field_type = spec.key_kind().spec().field_type();
        f.help_text = crate::i18n::builtin::system_help(spec.key_help());
        f
    }

    pub fn primary_key() -> Self {
        let mut f = Field::new("id", super::types::integer::TYPE);
        f.readonly = true;
        f.help_text = crate::i18n::builtin::system_help("primary-key");
        f
    }
    /// Hide the field from tables, or show it again. Hiding also switches the search off: a hidden field is often a key or a token nobody should
    /// guess, so the search box never looks in it unless it is switched on after. Every place that hides a field goes through here.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden {
            self.searchable = false;
        }
    }
    /// Is the value one Headla fills in itself: a stamp or a key (`kind`), or the order of the links when `collection`, the one of the field, is a
    /// junction? Such a field is made hidden, and a hidden one is never searched (see [`Field::set_hidden`]).
    pub fn filled_by_headla(&self, collection: &super::Collection) -> bool {
        self.kind.is_some() || super::recipes::m2m::is_link_order(collection, self)
    }
    /// Does the field have a column in the table of its collection?
    pub fn has_column(&self) -> bool {
        self.field_type.has_column()
    }
    /// What the admin calls the field: its label, else its key written as words.
    pub fn title(&self) -> String {
        self.label
            .clone()
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| super::title_case(&self.field))
    }
    /// "Fill in with the time when `field` becomes `value`" (issue #317): the two options of a date and time control, when both are given.
    pub fn set_when(&self) -> Option<(&str, &str)> {
        let get = |key: &str| {
            self.control_options
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        (self.field_type.api_name() == "dateTime")
            .then(|| Some((get("set_when_field")?, get("set_when_value")?)))
            .flatten()
    }
    pub fn is_pk(&self) -> bool {
        self.field == "id"
    }
    /// Does the field point at something: another item, or a person who signs in (`users::link`, a uuid that is no relation)?
    pub fn is_link(&self) -> bool {
        self.field_type.is_relation() || crate::users::link::points_at_users(self)
    }
    /// May a formula or a `set` rule give the field its value? Not the key, and not a link: every link that is written passes the
    /// checks of a link a client sends (issue #1229), and a worked out one could name any person (issue #1438).
    pub fn takes_worked_out_value(&self) -> bool {
        !self.is_pk() && !self.is_link()
    }
    /// Does a formula work the value out? One that a link was saved with before it was refused does nothing.
    pub fn is_calculated(&self) -> bool {
        self.formula.is_some() && self.takes_worked_out_value()
    }
    pub fn is_auto(&self) -> bool {
        self.is_pk() || self.kind.is_some()
    }
}

/// Choices as a list of strings, from `["a", {"value": "b"}]` or `"a, b"`.
pub fn parse_choices(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a
            .iter()
            .filter_map(|c| match c {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o
                    .get("value")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                _ => None,
            })
            .collect(),
        Value::String(s) => s
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn choices_from_lists_and_text() {
        assert_eq!(
            parse_choices(&json!(["a", {"value": "b"}, 3])),
            vec!["a", "b"]
        );
        assert_eq!(parse_choices(&json!(" a, ,b ")), vec!["a", "b"]);
        assert!(parse_choices(&json!(null)).is_empty());
        assert!(Field::primary_key().is_auto());
    }
}
