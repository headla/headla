//! The bodies that make or change a field: `POST /fields/{collection}` (and the fields given with a new collection) takes a
//! [`FieldBody`], `PATCH /fields/{collection}/{field}` takes a [`FieldChange`] (issue #820). Two shapes, so the document of each
//! route says what that route reads: a new field names itself and its type and may say what it holds (`meta.kind`); a change
//! does none of these.
//!
//! A value that is left out stays as it is (or, for a new field, is the type's own); a few are written as `null` on purpose (a
//! control, format or place reset to the one the type gives), and those are `Option<Option<T>>`.

use crate::nullable::nullable;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The choices of a field, as the values alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChoiceValues {
    pub choices: Vec<String>,
}

/// The `meta` of a change of a field; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldMetaChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    /// Does the search box of the list look in the field (issue #105)?
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub searchable: Option<bool>,
    /// Is a long text also found by its words, in the search language of its collection (issue #293)? Only a long text that is searched and not hidden may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_text: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readonly: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// `main` or `details`; `null`: the place of the control (issue #495).
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub place: Option<Option<String>>,
    /// `full` or `half`; `null`: as the control needs (issue #284).
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub width: Option<Option<String>>,
    /// The heading of a section; `null` or empty text takes it away.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub section: Option<Option<String>>,
    /// Can a person fold the section? Only under a heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapsible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<ChoiceValues>,
    /// `null`: the control the type gives.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub control: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub control_options: Option<Value>,
    /// `null`: the format the type gives.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub format: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub format_options: Option<Value>,
    /// The formula that works the value out (issue #95); `null` or empty text removes it.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub formula: Option<Option<String>>,
    /// The form rules of the field (issue #95); the list replaces the rules the field has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<super::model_rules::RuleShape>>,
}

/// The `meta` of a new field: what a change may set too, and what the field holds. What is left out is the type's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldMetaBody {
    #[serde(flatten)]
    pub set: FieldMetaChange,
    /// `["m2o"]` for a relation, or a value Headla fills in (`date-created`, …). Only a new field says it; a change keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Vec<String>>,
}

/// The `schema` of a field that is made or changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldSchemaBody {
    /// A value of the field's type (null: none).
    #[serde(default)]
    pub default_value: Value,
    #[serde(default)]
    pub is_unique: bool,
    /// An index on this field alone.
    #[serde(default)]
    pub is_indexed: bool,
    /// The collection a relation field points at. A change may only repeat the one the field has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreign_key_table: Option<String>,
}

/// The `schema` of a change of a field: what a change names is set and what it leaves out stays (a new field's [`FieldSchemaBody`]
/// is the type's own for what is left out).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldSchemaChange {
    /// A value of the field's type; `null`: none.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub default_value: Option<Option<Value>>,
    /// The collection a relation field points at. A change may only repeat the one the field has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreign_key_table: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_unique: Option<bool>,
    /// An index on this field alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_indexed: Option<bool>,
}

/// `POST /fields/{collection}`, and each of the fields given with a new collection: a new field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldBody {
    /// The key of the new field.
    #[cfg_attr(feature = "openapi", schema(schema_with = crate::identifier::new_key))]
    pub field: String,
    /// One of the field types the server knows (the document lists them); left out: `string`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub field_type: Option<String>,
    #[serde(default)]
    pub meta: FieldMetaBody,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<FieldSchemaBody>,
}

/// `PATCH /fields/{collection}/{field}`: what a change of a field sets; what is left out stays. The key, the type and what the
/// field holds do not change here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldChange {
    #[serde(default)]
    pub meta: FieldMetaChange,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<FieldSchemaChange>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorded::round_trip;

    #[test]
    fn a_new_field_and_a_change_are_written_as_the_admin_sends_them() {
        let new: FieldBody = round_trip(
            r#"{"field":"title","type":"string","meta":{"required":true,"hidden":false,"readonly":false,"help_text":"","label":"","options":{"choices":[]},"control":null,"control_options":{},"format":"plain","format_options":{}},"schema":{"default_value":null,"is_unique":false,"is_indexed":true}}"#,
        );
        assert_eq!(new.meta.set.control, Some(None), "null resets the control");
        assert_eq!(new.meta.set.format, Some(Some("plain".into())));
        let change: FieldChange = round_trip(
            r#"{"meta":{"required":false,"place":null},"schema":{"default_value":"x","is_unique":true,"is_indexed":false}}"#,
        );
        // A change sets what it names: a member left out stays, and a default of `null` clears it.
        let only: FieldChange = round_trip(r#"{"meta":{},"schema":{"is_unique":true}}"#);
        assert_eq!(
            only.schema.map(|s| (s.is_indexed, s.default_value)),
            Some((None, None))
        );
        let cleared: FieldChange = round_trip(r#"{"meta":{},"schema":{"default_value":null}}"#);
        assert_eq!(cleared.schema.and_then(|s| s.default_value), Some(None));
        assert!(change.meta.control.is_none() && change.meta.place == Some(None));
        let relation: FieldBody = round_trip(
            r#"{"field":"author","type":"integer","meta":{"kind":["m2o"]},"schema":{"default_value":null,"is_unique":false,"is_indexed":false,"foreign_key_table":"authors"}}"#,
        );
        assert_eq!(relation.meta.kind, Some(vec!["m2o".into()]));
        // A new field names itself (issue #820): a body without `field` is a change, not a new field.
        assert!(serde_json::from_str::<FieldBody>(r#"{"meta":{}}"#).is_err());
        assert!(serde_json::from_str::<FieldChange>(r#"{"schema":null}"#)
            .is_ok_and(|c| c.schema.is_none()));
    }
}
