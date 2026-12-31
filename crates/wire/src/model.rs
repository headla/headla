//! The shapes of the data model answers: collections (`/collections`), fields (`/fields`), relations (`/relations`), the SQL a change
//! would run, and what a rename touches (`model_rename`, named here too). What the admin sends to change the model is in `model_change`.
//!
//! The type of a field is a word of the field types of `headla-core` (`string`, `text`, `integer`, `float`, `boolean`, `dateTime`,
//! `json`, `uuid`, `m2o`, …): a reader turns it into a `FieldType`, so a new type needs no edit here.

pub use crate::model_relation::{MadeRelation, Relation, RelationSchema};
pub use crate::model_rename::{Impact, Renamed, RenamedItem};
use serde::Serialize;
use serde_json::Value;

/// The options of a collection.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollectionMeta {
    pub collection: String,
    pub icon: String,
    pub color: String,
    pub description: String,
    pub is_single: bool,
    /// The ID type of its items: `uuid4` (a random UUID), `uuid7` (a time-ordered UUID) or `number` (issue #286).
    pub id_type: String,
    /// The field that names an item (none: the first short text).
    pub title_field: Option<String>,
    /// What it is called (none: its key written as words).
    pub label: Option<String>,
    /// The folder of the sidebar it is in (none: on its own).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Where it stands in the sidebar: lower first (0 is not written).
    #[serde(skip_serializing_if = "crate::read::is_zero")]
    pub sort: i64,
    /// What one item is called (none: "item").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub singular: Option<String>,
    /// What several items are called (none: "items").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plural: Option<String>,
    /// The text search configuration its long texts are searched in: `simple` (whole words, any language) or a language such as
    /// `english`, whose words are found by their stems (issue #293).
    pub search_language: String,
    pub hidden: bool,
}

/// The table of a collection.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Table {
    pub name: String,
}

/// An index on several fields of a collection.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Index {
    pub name: String,
    /// The fields it covers, in order.
    pub fields: Vec<String>,
    /// No two items may hold the same values in these fields (the two links of a junction collection); not written when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
}

/// One collection, as `GET /collections` shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Collection {
    pub collection: String,
    /// Does it belong to Headla (`files`)? Such a collection is read and changed through its own route, never through `/items`.
    pub system: bool,
    pub meta: CollectionMeta,
    pub schema: Table,
    /// The indexes on several fields.
    pub indexes: Vec<Index>,
}

/// One choice of a field with a fixed set of values: the text shown and the value kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Choice {
    pub text: String,
    pub value: String,
}

/// The options of a field that has choices.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Choices {
    pub choices: Vec<Choice>,
}

/// How a field is kept and edited.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldMeta {
    pub required: bool,
    pub readonly: bool,
    pub hidden: bool,
    /// Does the search box of the list look in the field (issue #105)?
    pub searchable: bool,
    /// Is a long text also found by its words, in the search language of its collection (issue #293)? Off by default.
    pub full_text: bool,
    pub help_text: String,
    pub label: Option<String>,
    /// Where the item form puts the field: `main` (the writing column) or `details` (the rail). Always set: the place of the control when
    /// none was chosen (issue #495).
    pub place: String,
    /// How much of a row of the item form the field takes: `full` or `half`; none: as its control needs (issue #284).
    pub width: Option<String>,
    /// The heading of the section that starts at this field in the item form, if any.
    pub section: Option<String>,
    /// Can a person fold the section this field's heading starts?
    pub collapsible: bool,
    /// What the field is besides its type: `m2o`, or a value Headla fills in (`date-created`, …); none for a plain field.
    pub kind: Option<Vec<String>>,
    pub options: Option<Choices>,
    /// How the value is edited (always set: the one the type gives, when none was chosen).
    pub control: String,
    /// The options of the control, complete (a document the control reads).
    pub control_options: Value,
    /// How the value is shown in tables (always set).
    pub format: String,
    pub format_options: Value,
    /// The formula that works the value out from the other fields (issue #95); none for a field that is typed in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// The form rules of the field (issue #95).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<super::model_rules::RuleShape>,
}

/// What the database knows of a field.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldSchema {
    pub name: String,
    pub is_primary_key: bool,
    pub has_auto_increment: bool,
    pub is_nullable: bool,
    pub is_unique: bool,
    /// An index on this field alone speeds up lists that filter or sort by it.
    pub is_indexed: bool,
    pub default_value: Value,
    pub foreign_key_table: Option<String>,
    pub foreign_key_column: Option<String>,
    /// What happens to the link when the target is deleted.
    pub on_delete: Option<String>,
    /// For a field with no column: the field of the other collection that points back (a one-to-many)…
    pub related_field: Option<String>,
    /// …or the junction collection and its field (a many-to-many).
    pub junction_collection: Option<String>,
    pub junction_field: Option<String>,
    /// For a link: the kind of key of the collection it points at (`number`, `uuid`, `text`), as the server reads and checks the
    /// keys the link holds, also for a collection the caller does not see (issue #1028). Not written for a field that is no link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_key: Option<String>,
}

/// One field, as `GET /fields` shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Field {
    pub collection: String,
    pub field: String,
    /// A word of the field types of `headla-core`.
    #[serde(rename = "type")]
    pub field_type: String,
    pub meta: FieldMeta,
    pub schema: FieldSchema,
    /// What the caller may do with the column (issue #577): a field is listed when it may do at least one of them. A field the caller
    /// may create or update and not read is listed with `can_read` false.
    pub can_read: bool,
    pub can_create: bool,
    pub can_update: bool,
}

/// The SQL a change would run (`?preview=true` on a `POST`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SqlPreview {
    pub sql: Vec<String>,
}

crate::json_read!(CollectionMeta {
    collection,
    icon: default,
    color: default,
    description: default,
    is_single: default,
    id_type: default,
    title_field: default,
    label: default,
    group: default,
    sort: default,
    singular: default,
    plural: default,
    search_language: default,
    hidden: default
});

crate::json_read!(Table { name });

crate::json_read!(Index {
    name,
    fields,
    unique: default
});

crate::json_read!(Collection {
    collection,
    system: default,
    meta,
    schema,
    indexes: default
});

crate::json_read!(Choice { text, value });

crate::json_read!(Choices { choices });

crate::json_read!(FieldMeta {
    required: default,
    readonly: default,
    hidden: default,
    searchable: default,
    full_text: default,
    help_text: default,
    label: default,
    place: default,
    width: default,
    section: default,
    collapsible: default,
    kind: default,
    options: default,
    control: default,
    control_options: default,
    format: default,
    format_options: default,
    formula: default,
    rules: default
});

crate::json_read!(FieldSchema {
    name,
    is_primary_key: default,
    has_auto_increment: default,
    is_nullable: default,
    is_unique: default,
    is_indexed: default,
    default_value: default,
    foreign_key_table: default,
    foreign_key_column: default,
    on_delete: default,
    related_field: default,
    junction_collection: default,
    junction_field: default,
    related_key: default
});

crate::json_read!(Field {
    collection,
    field,
    field_type: "type",
    meta,
    schema,
    can_read: default,
    can_create: default,
    can_update: default
});

crate::json_read!(SqlPreview { sql });

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
