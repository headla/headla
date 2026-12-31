//! Relation kinds: how a field points at items of another collection. A kind is a registry entry (one module in
//! this folder with `pub static ENTRY`; the list is generated from the folder by `headla-registry-build`), and
//! the SQL of each kind is the module of the same name in `headla-db`. Many-to-one is the only kind today; a
//! one-to-many, many-to-many or one-to-one is a new module in each. The deep read and the nested write ask the kind
//! (`headla-services` `items/read/expand.rs` and `items/write/nested.rs`): the kind says which keys, the item service
//! reads the targets like any other items (the grants and row-level security apply), and the kind puts them back. A
//! kind never reads target rows.

use crate::items::Item;
use crate::items::Key;
use crate::model::Field;
use crate::presentation::Meta;
use crate::registry::{Entry, Registry};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Does a field of the kind hold one target or a list of them?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    One,
    Many,
}

/// What happens to a link when the target is deleted (the `ON DELETE` rule of the foreign key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeleteRule {
    /// The field becomes empty (`ON DELETE SET NULL`).
    #[serde(rename = "SET NULL")]
    SetNull,
    /// The item that holds the link is deleted too (`ON DELETE CASCADE`).
    #[serde(rename = "CASCADE")]
    Cascade,
    /// The target can not be deleted while it is linked (`ON DELETE RESTRICT`).
    #[serde(rename = "RESTRICT")]
    Restrict,
}

impl DeleteRule {
    /// How it reads in the data model: "set to empty".
    pub fn label(self) -> &'static str {
        match self {
            DeleteRule::SetNull => "set to empty",
            DeleteRule::Cascade => "delete the item too",
            DeleteRule::Restrict => "refuse to delete",
        }
    }

    /// The rule as PostgreSQL and `headla_relations.on_delete` spell it.
    pub fn sql(self) -> &'static str {
        match self {
            DeleteRule::SetNull => "SET NULL",
            DeleteRule::Cascade => "CASCADE",
            DeleteRule::Restrict => "RESTRICT",
        }
    }

    /// The rule a name in the API or the database stands for.
    pub fn parse(name: &str) -> Option<DeleteRule> {
        [
            DeleteRule::SetNull,
            DeleteRule::Cascade,
            DeleteRule::Restrict,
        ]
        .into_iter()
        .find(|r| {
            r.sql().eq_ignore_ascii_case(name.trim())
                || r.sql().replace(' ', "_").eq_ignore_ascii_case(name.trim())
        })
    }
}

/// When the targets of a nested change are written, relative to the item that holds the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Before the item: it needs their keys (a many-to-one).
    BeforeParent,
    /// After the item: they need its key (a one-to-many).
    AfterParent,
}

/// What a value written to a relation field asks for: targets to create or update (objects), and keys to
/// link or unlink.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Nested {
    pub create: Vec<Value>,
    pub update: Vec<Value>,
    pub link: Vec<Value>,
    pub unlink: Vec<Value>,
    /// The value names the whole set (a list): what is linked and not named is unlinked.
    pub replace: bool,
}

/// Where the keys of the targets are found when the row holds none: rows of `collection` that hold the key of the
/// item in column `owner` and the key of the target in column `target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub collection: String,
    pub owner: String,
    pub target: String,
    /// The rows are the targets themselves (a link is setting `owner` on a target) and not rows that only link
    /// (a link is a new row).
    pub direct: bool,
}

/// A relation as the data model lists it: the field that holds it and the collection it points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    pub collection: String,
    pub field: String,
    pub related_collection: String,
}

impl Link {
    /// The rows of the related collection whose back-pointing field (`Field::related_field`) holds the key of the item: the
    /// targets themselves (a one-to-many, or the side of a one-to-one without the key).
    pub fn back(f: &Field) -> Option<Link> {
        Some(Link {
            collection: f.related_collection.clone()?,
            owner: f.related_field.clone()?,
            target: "id".into(),
            direct: true,
        })
    }
}

impl Relation {
    /// The relation of `field` in `collection`, when it is one.
    pub fn of(collection: &str, field: &Field) -> Option<Relation> {
        let related = field.related_collection.as_ref()?;
        field.field_type.is_relation().then(|| Relation {
            collection: collection.to_string(),
            field: field.field.clone(),
            related_collection: related.clone(),
        })
    }
}

/// A kind of relation.
pub trait RelationKind: Entry {
    /// What a person reads about the kind.
    fn meta(&self) -> Meta;

    /// One target or a list.
    fn shape(&self) -> Shape;

    /// A field of this kind pointing at `related`: the type, the relation and what else the kind needs.
    fn define(&self, name: &str, related: &str) -> Field;

    /// What happens to a link when its target is deleted, when the field does not choose: the field becomes empty unless
    /// the kind says otherwise.
    fn delete_rule(&self) -> DeleteRule {
        DeleteRule::SetNull
    }

    /// The rules a field of this kind may choose from (`Field::on_delete`); only the default one when it has no choice.
    fn delete_rules(&self) -> &'static [DeleteRule] {
        &[DeleteRule::SetNull]
    }

    /// The recipe that makes a field of this kind (its id) and whether the request names the related collection as the one
    /// the recipe starts at (the field of this kind is on the other side of what the recipe adds first).
    fn made_by(&self) -> (&'static str, bool) {
        (self.id(), false)
    }

    /// Does a target belong to one item at most (a one-to-one)? Then linking one that another item holds is refused.
    fn exclusive(&self) -> bool {
        false
    }

    /// The value a plain field name (`fields=profile`) gives for the keys of a field with no column: a list, or for a field
    /// that holds one target the key or null.
    fn keys_value(&self, keys: &[Key]) -> Value {
        Value::Array(keys.iter().map(|k| k.to_value()).collect())
    }

    /// The id of the control a field of this kind gets when none is set.
    fn default_control(&self) -> &'static str;

    /// The id of the format a field of this kind gets when none is set: the title of the one target, or the list of them.
    fn default_format(&self) -> &'static str {
        match self.shape() {
            Shape::One => "related-item-title",
            Shape::Many => "related-items",
        }
    }

    /// Before or after the item that holds the field.
    fn phase(&self) -> Phase;

    /// What a written value asks for, or why it can not be read. A value the kind leaves to the ordinary value
    /// check (it is not a nested change) gives an empty [`Nested`]. A kind reads one target or a list of them, as its shape says,
    /// unless it says otherwise.
    fn parse_nested(&self, value: &Value) -> Result<Nested, String> {
        match self.shape() {
            Shape::One => crate::model::nested::parse_one(value),
            Shape::Many => crate::model::nested::parse_many(value),
        }
    }

    /// Where the keys of the targets are found when the row holds none (a field with no column): the rows that link
    /// back to the item. None when the row holds the key (`keys` then says which).
    fn link(&self, _f: &Field) -> Option<Link> {
        None
    }

    /// The keys of the targets that `rows` link to through field `f`, each once (one batch, no read per row). A field with a
    /// column holds them in it; a field with no column holds none, and its keys come from the link rows ([`Self::link`]).
    fn keys(&self, rows: &[Item], f: &Field) -> Vec<Key> {
        if !f.field_type.has_column() {
            return vec![];
        }
        // Only keys of the kind the linked collection holds: anything else names no target (issue #509). A collection whose kind
        // is not known here (outside the snapshot, such as the users) keeps every key: its keys are never taken for numbers.
        let mut keys = crate::model::nested::column_keys(rows, &f.field);
        if let Some(kind) = f.related_key {
            keys.retain(|k| k.is_of(kind));
        }
        keys
    }

    /// The value of a row for the field: what the row holds (`raw`; for a field with no column the list of keys read
    /// from its link rows) replaced by the target found for it: the one target or null, or the list of the targets found, as
    /// the shape says unless the kind says otherwise.
    fn attach(&self, raw: &Value, found: &HashMap<Key, Value>) -> Value {
        match self.shape() {
            Shape::One => crate::model::nested::attach_one(raw, found),
            Shape::Many => crate::model::nested::attach_list(raw, found),
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/relations.rs"));

/// The built-in relation kinds, as a registry of their own.
pub fn builtin() -> Registry<dyn RelationKind> {
    Registry::new(entries())
}

/// The built-in relation kinds as one shared value.
pub fn shared() -> &'static Registry<dyn RelationKind> {
    static SHARED: OnceLock<Registry<dyn RelationKind>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The kind of relation a field is, when it is one: its stored type names the kind.
pub fn of(field: &Field) -> Option<&'static dyn RelationKind> {
    if field.field_type.is_relation() {
        shared().get(field.field_type.spec().id())
    } else {
        None
    }
}

/// The kind with this id (`m2o`).
pub fn kind(id: &str) -> Option<&'static dyn RelationKind> {
    shared().get(id)
}

#[cfg(test)]
#[path = "relations_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "one_to_one_tests.rs"]
mod one_to_one_tests;
