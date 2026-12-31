//! More of a field as the admin knows it: the text of a value that is no value or a text, which the form of an item and the
//! sample of the data model editor both start from; and the key a link holds, read by the kind of key of the collection it points
//! at (issue #977), in one place for every control, filter and default that reads one.

use super::{CollectionInfo, FieldInfo};
use crate::i18n::{isolate, t};
use headla_core::model::id_types::KeyKind;
use headla_core::{FieldType, Key};
use headla_wire::model::Field;
use serde_json::Value;

/// The key a text names for a link to a collection whose keys are of `kind`: a key of that kind only (`acme` is a key of a text
/// collection and no key of a number one). A key of any kind when the admin does not know the collection's kind.
pub fn link_key(kind: Option<KeyKind>, text: &str) -> Option<Key> {
    kind.map_or_else(|| Key::read(text), |k| k.parse(text))
}

/// The field `name` of `kind` (the word of `FieldInfo::kind`) that points at `related`, as the core knows it, so the core's rules about
/// what a field may have are asked and not written again. None for a kind this admin does not know.
pub fn core_field(name: &str, kind: &str, related: Option<&str>) -> Option<headla_core::Field> {
    let mut field = headla_core::Field::new(name, FieldType::from_api(kind)?);
    field.related_collection = related.map(String::from);
    Some(field)
}

impl FieldInfo {
    /// The text of a value that is nothing (empty) or a text (a date and time cut to the minute, `2026-01-31T09:30`); None
    /// for any other value, whose text the caller makes.
    pub fn plain_text(&self, v: &Value) -> Option<String> {
        match v {
            Value::Null => Some(String::new()),
            Value::String(s) if self.kind == "dateTime" => Some(s.chars().take(16).collect()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        }
    }

    /// The key a text names for this link, of the kind of key of the collection it points at ([`link_key`]).
    pub fn link_key(&self, text: &str) -> Option<Key> {
        link_key(self.related_key, text)
    }

    /// What the person reads for a value of this field: the text of its choice, else the value written as words ("published" is "Published").
    pub fn value_text(&self, value: &str) -> String {
        self.choices
            .iter()
            .position(|c| c == value)
            .and_then(|i| self.choice_texts.get(i))
            .filter(|t| !t.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| headla_core::title_case(value))
    }

    /// A field of a test: its key, its data type and its kinds.
    #[cfg(test)]
    pub fn of_kinds(name: &str, kind: &str, kinds: &[&str]) -> FieldInfo {
        FieldInfo {
            field: name.into(),
            kind: kind.into(),
            kinds: kinds.iter().map(|k| k.to_string()).collect(),
            ..FieldInfo::default()
        }
    }
}

/// The values of the choices of a field and what the person reads for each, in the same order.
pub(super) fn choices_of(f: &Field) -> (Vec<String>, Vec<String>) {
    f.meta
        .options
        .iter()
        .flat_map(|o| o.choices.iter())
        .map(|c| (c.value.clone(), c.text.clone()))
        .unzip()
}

/// A rule as the API shows it, as the form evaluates it.
pub(super) fn rule_of(r: &headla_wire::model_rules::RuleShape) -> headla_core::items::rules::Rule {
    headla_core::items::rules::Rule {
        action: r.action.clone(),
        when: r.when.clone(),
        value: r.value.clone(),
        message: r.message.clone(),
    }
}

impl FieldInfo {
    pub fn type_label(&self) -> String {
        // The related collection is named in the language of the admin, as everywhere else (issue #995).
        let related = || super::built_in_title(&self.related.clone().unwrap_or_default());
        match self.kind.as_str() {
            "string" => t!("common-short-text"),
            "text" => t!("common-long-text"),
            "integer" => t!("common-integer"),
            "float" => t!("common-decimal"),
            "boolean" => t!("common-boolean"),
            "dateTime" => t!("common-date-time"),
            "json" => t!("common-structured-data"),
            "uuid" => t!("common-unique-id"),
            "m2o" => t!("state-schema-relation", related = isolate(&related())),
            "o2m" => t!("state-schema-one-to-many", related = isolate(&related())),
            "m2m" => t!("state-schema-many-to-many", related = isolate(&related())),
            "o2o" | "o2o-inverse" => {
                t!("state-schema-one-to-one", related = isolate(&related()))
            }
            other => other.to_string(),
        }
    }
}

impl CollectionInfo {
    /// The kind of key of the collection's items: the kind of its ID type (an empty ID type is a number, as on the server).
    pub fn key_kind(&self) -> KeyKind {
        headla_core::model::id_types::of(&self.id_type).key_kind()
    }

    /// Did the project make the collection? The files belong to Headla: they have a section of their own in the sidebar, where a folder and a
    /// place change nothing (issue #1847).
    pub fn of_project(&self) -> bool {
        self.name != headla_core::files::COLLECTION
    }
}
