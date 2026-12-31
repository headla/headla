//! Field types: the closed enum of stored types ([`FieldType`]) and, for each, one module in this folder that holds
//! its behaviour ([`TypeSpec`]: its name in the API and its aliases, how a written value is read and checked,
//! whether it is a relation). The list is generated from the folder (`headla-registry-build`); the SQL side of
//! each type is the module of the same name in `headla-db`. `FieldType::` is named only here, in `headla-db`'s
//! `query/types` and in tests (`crates/arch/tests/enums.rs`): other code asks the type.

use crate::error::ApiResult;
use crate::model::Field;
use crate::registry::{Entry, Registry};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::OnceLock;

/// The type a field is stored as. The names are the stored ones (the `type` of a field in the API of a
/// client may also be one of the aliases of a type).
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum FieldType {
    #[serde(rename = "string")]
    String,
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "integer")]
    Integer,
    #[serde(rename = "float")]
    Float,
    #[serde(rename = "boolean")]
    Boolean,
    #[serde(rename = "dateTime")]
    DateTime,
    #[serde(rename = "json")]
    Json,
    #[serde(rename = "uuid")]
    Uuid,
    #[serde(rename = "m2o")]
    M2o,
    #[serde(rename = "o2m")]
    O2m,
    #[serde(rename = "m2m")]
    M2m,
    #[serde(rename = "o2o")]
    O2o,
    #[serde(rename = "o2o-inverse")]
    O2oInverse,
}

/// How the filter builder treats the values of a type (issue #40): which conditions it offers and what kind of input the value is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterClass {
    /// Words: contains, is, starts with.
    Text,
    /// Numbers: =, ≠, <, >, between.
    Number,
    /// Days and times: before, after, between, in the last days.
    Date,
    /// Yes or no.
    Bool,
    /// An item of another collection: is, is any of.
    Relation,
}

/// What a field type is, once: one module per type in this folder, each with `pub static ENTRY`.
pub trait TypeSpec: Entry {
    /// The value of the enum this entry describes.
    fn field_type(&self) -> FieldType;

    /// The name sent to clients (a relation is an integer with an `m2o` kind).
    fn api_name(&self) -> &'static str;

    /// Other names a client may use for the type.
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    /// Read and check one written value (not null) of a field of this type.
    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value>;

    /// Is the type a relation to another collection (a many-to-one)?
    fn is_relation(&self) -> bool {
        false
    }

    /// The relation type a field of this type becomes when it names a related collection.
    fn relation(&self) -> Option<FieldType> {
        None
    }

    /// How the filter builder treats the values of the type (words by default).
    fn filter_class(&self) -> FilterClass {
        FilterClass::Text
    }

    /// Does a field of this type have a column in the table of its collection? A one-to-many or many-to-many
    /// field has none: its value is read from the other collection or the junction.
    fn has_column(&self) -> bool {
        true
    }

    /// Is a hit of the global search in a field of this type shown as a line of its text, with the words marked (issue #29)? A text type is.
    fn shown_as_text(&self) -> bool {
        false
    }

    /// May a field of this type be found by its words through a full-text index (its `full_text` switch, issue #293)? Long text may.
    fn by_words(&self) -> bool {
        false
    }

    /// May a field of this type have an index? Long text (its values can be too large for an index) and JSON (compared whole
    /// only) may not; a field with no column may not.
    fn indexable(&self) -> bool {
        self.has_column()
    }
}

include!(concat!(env!("OUT_DIR"), "/types.rs"));

/// The built-in field types, as a registry of their own.
pub fn builtin() -> Registry<dyn TypeSpec> {
    Registry::new(entries())
}

/// The built-in field types as one shared value.
pub fn shared() -> &'static Registry<dyn TypeSpec> {
    static SHARED: OnceLock<Registry<dyn TypeSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The entry of a type (a test makes sure every type has one).
pub fn of(kind: FieldType) -> &'static dyn TypeSpec {
    shared()
        .all()
        .iter()
        .copied()
        .find(|t| t.field_type() == kind)
        .unwrap_or(&string::ENTRY)
}

impl FieldType {
    /// The behaviour of the type.
    pub fn spec(self) -> &'static dyn TypeSpec {
        of(self)
    }

    /// Name sent to clients (relations are integers with an `m2o` kind).
    pub fn api_name(&self) -> &'static str {
        of(*self).api_name()
    }

    /// Type from an API name, accepting common aliases.
    pub fn from_api(name: &str) -> Option<FieldType> {
        shared()
            .all()
            .iter()
            .find(|t| t.id() == name || t.aliases().contains(&name))
            .map(|t| t.field_type())
    }

    /// How the filter builder treats the values of the type.
    pub fn filter_class(self) -> FilterClass {
        of(self).filter_class()
    }

    /// Does a field of the type have a column in its table? False for a field read from other items.
    pub fn has_column(self) -> bool {
        of(self).has_column()
    }

    /// Is a hit in a field of the type shown as a line of its text?
    pub fn shown_as_text(self) -> bool {
        of(self).shown_as_text()
    }

    /// May a field of the type be found by its words (issue #293)?
    pub fn by_words(self) -> bool {
        of(self).by_words()
    }

    /// May a field of the type have an index?
    pub fn indexable(self) -> bool {
        of(self).indexable()
    }

    /// Is it a relation to another collection?
    pub fn is_relation(self) -> bool {
        of(self).is_relation()
    }

    /// The relation type a field of this type becomes when it names a related collection.
    pub fn as_relation(self) -> Option<FieldType> {
        of(self).relation()
    }
}

#[cfg(test)]
pub(crate) mod fixture_tests;

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
