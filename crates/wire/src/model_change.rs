//! The bodies that change the data model: a new collection, a change to one, the order of fields, a relation made from a
//! recipe, the conversion of a link to a one-to-one, and a rename. The bodies of a new field and a change of one are in
//! `model_field`.
//!
//! A value that is left out stays as it is; a few are written as `null` on purpose (a title field removed), and those are
//! `Option<Option<T>>`.

use crate::model_field::FieldBody;
use crate::nullable::nullable;
use serde::{Deserialize, Serialize};

/// The options a new collection starts with; what is left out is empty (or `false`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default)]
pub struct NewCollectionMeta {
    pub icon: String,
    pub color: String,
    pub description: String,
    pub is_single: bool,
    /// The ID type of the items (the document lists the ID types the server knows: `number`, `uuid4`, `uuid7`). Empty: `uuid4`,
    /// the default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id_type: String,
    /// The search language of its long texts, a text search configuration such as `english`. Empty: `simple`, whole words in any
    /// language (issue #293).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub search_language: String,
}

/// `POST /collections`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewCollection {
    #[cfg_attr(
        feature = "openapi",
        schema(required = true, schema_with = crate::identifier::new_key)
    )]
    pub collection: String,
    #[serde(default)]
    pub meta: NewCollectionMeta,
    #[serde(default)]
    pub fields: Vec<FieldBody>,
}

/// What `PATCH /collections/{collection}` changes; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollectionMetaChange {
    /// An icon name; empty: the default icon; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// `#rrggbb`; empty: the default colour; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Empty: none; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What the admin calls the collection; empty: its key written as words; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Does the collection hold one item (a page of settings, say); not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_single: Option<bool>,
    /// The folder of the sidebar; empty: none; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Where it stands in the sidebar: lower first; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<i64>,
    /// What one item is called; empty: "item"; not given: unchanged (issue #316).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singular: Option<String>,
    /// What several items are called; empty: "items"; not given: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plural: Option<String>,
    /// The ID type of items made from now on; only one with the same kind of key as the collection's is taken (`uuid4` and
    /// `uuid7` switch, a number stays a number); not given: unchanged (issue #286).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_type: Option<String>,
    /// The search language of its long texts, a text search configuration such as `english`; empty: `simple`; not given: unchanged
    /// (issue #293).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_language: Option<String>,
    /// `null`: no title field; not given: unchanged.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub title_field: Option<Option<String>>,
}

/// `PATCH /collections/{collection}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollectionChange {
    #[serde(default)]
    pub meta: CollectionMetaChange,
}

/// `POST /indexes/{collection}`: an index on several fields, in the order they are to have.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewIndex {
    #[cfg_attr(feature = "openapi", schema(min_items = 2))]
    pub fields: Vec<String>,
}

/// `PUT /fields/{collection}`: the names of the fields in the order they are to have.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldOrder {
    pub fields: Vec<String>,
}

/// `POST /relations`: a relation made from a recipe (`kind`: `m2o`, `o2m` or `m2m`), with the names the recipe needs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewRelation {
    pub kind: String,
    pub collection: String,
    pub related: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub junction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_delete: Option<String>,
}

/// `POST /relations/convert`: a many-to-one field to make one-to-one, and the optional alias on the other side.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Conversion {
    pub collection: String,
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

/// `POST …/rename`: the new key and the days the old key keeps working (0: it stops at once).
/// The API reads a missing `alias_days` as 0, so the document does not require it; 365 is the most it takes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RenameBody {
    #[cfg_attr(feature = "openapi", schema(schema_with = crate::identifier::new_key))]
    pub to: String,
    #[cfg_attr(feature = "openapi", schema(required = false, maximum = 365))]
    pub alias_days: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorded::round_trip;
    use serde_json::json;

    #[test]
    fn the_collection_bodies_are_written_as_recorded() {
        let new: NewCollection = round_trip(
            r##"{"collection":"posts","meta":{"icon":"file","color":"#2e7d6b","description":"","is_single":false},"fields":[{"field":"created_at","type":"dateTime","meta":{"hidden":true,"readonly":true,"kind":["date-created"]}}]}"##,
        );
        assert_eq!(new.fields.len(), 1);
        let change: CollectionChange = round_trip(
            r#"{"meta":{"icon":"","color":"","description":"","label":"Posts","title_field":null}}"#,
        );
        assert_eq!(change.meta.title_field, Some(None));
        assert_eq!(
            change.meta.icon.as_deref(),
            Some(""),
            "empty: the default icon"
        );
        // Every member of a change may be left out and then stays, as the document says (issue #820); the single switch is one.
        let empty: CollectionChange = round_trip(r#"{"meta":{}}"#);
        assert_eq!(empty, CollectionChange::default());
        let single: CollectionChange = round_trip(r#"{"meta":{"is_single":true}}"#);
        assert_eq!(single.meta.is_single, Some(true));
        let order = FieldOrder {
            fields: vec!["b".into(), "a".into()],
        };
        assert_eq!(
            serde_json::to_value(&order).unwrap(),
            json!({"fields": ["b", "a"]})
        );
    }

    #[test]
    fn the_relation_and_rename_bodies_leave_out_what_is_not_given() {
        let new: NewRelation = round_trip(
            r#"{"kind":"o2m","collection":"authors","related":"posts","field":"author","required":false}"#,
        );
        assert!(new.junction.is_none() && new.on_delete.is_none());
        let conversion: Conversion = round_trip(r#"{"collection":"posts","field":"author"}"#);
        assert!(conversion.alias.is_none());
        let rename: RenameBody = round_trip(r#"{"to":"articles","alias_days":30}"#);
        assert_eq!(rename.alias_days, 30);
    }
}
