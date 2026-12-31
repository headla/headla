//! The schema as the admin sees it: collections and fields (from `/collections` and `/fields`).

use super::{field_info, AppState};
use crate::features::items::api as items_api;
use crate::features::model::api as model_api;
use headla_core::model::id_types::KeyKind;
use headla_core::FieldType;
use headla_core::Width;
use headla_wire::items::Item;
use headla_wire::model::{Collection, Field, Index};
use serde_json::Value;
use std::collections::HashMap;

/// The kinds of a relation field (`FieldInfo::kind` of one): a field that points at one item, and the two that hold many
/// items and have no column of their own.
pub const RELATIONS: [&str; 5] = ["m2o", "o2m", "m2m", "o2o", "o2o-inverse"];

#[derive(Clone, PartialEq, Debug, Default)]
pub struct FieldInfo {
    pub field: String,
    /// What the admin calls the field (empty: its key written as words).
    pub label: String,
    /// string, text, integer, float, boolean, dateTime, json, uuid or m2o
    pub kind: String,
    pub required: bool,
    pub readonly: bool,
    pub hidden: bool,
    /// Does the search box of the list look in this field?
    pub searchable: bool,
    /// Is a long text also found by its words (issue #293)?
    pub full_text: bool,
    pub unique: bool,
    /// An index on this field alone.
    pub indexed: bool,
    pub primary: bool,
    pub help_text: String,
    /// Kinds of field: "m2o" for relations, or a value Headla fills in (date-created …).
    pub kinds: Vec<String>,
    pub choices: Vec<String>,
    /// What the person reads for each of `choices` (the same order).
    pub choice_texts: Vec<String>,
    pub related: Option<String>,
    pub default_value: Value,
    /// How the value is edited: `text`, `markdown`, `dropdown`, `tags`, … (always set; the API fills in
    /// the control the data type gives).
    pub control: String,
    /// The options of the control, complete (the API fills in the defaults).
    pub control_options: Value,
    /// How the value is shown in tables and pickers: `plain`, `badge`, `relative-date`, …
    pub format: String,
    pub format_options: Value,
    /// What the person may do with the column (issue #577).
    pub rights: super::FieldRights,
    /// Where the item form puts the field: the writing column or the details rail (issue #495).
    pub place: headla_core::Place,
    /// How much of a row the field takes in the item form; none: as its control needs (issue #284).
    pub width: Option<Width>,
    /// The heading of the section that starts at this field, and whether a person may fold it.
    pub section: Option<String>,
    pub collapsible: bool,
    /// The formula that works the value out from other fields (issue #95); the form shows the field as a result, not an input.
    pub formula: Option<String>,
    /// The form rules of the field (issue #95).
    pub rules: Vec<headla_core::items::rules::Rule>,
    /// Does a form rule lock the field for now (set by the live form, never stored; issue #1324)?
    pub locked_by_rule: bool,
    /// For a link: the kind of key of the collection it points at, as the server gives it (issues #509, #1028), also for a collection
    /// the admin does not see. None: not a link, or a server that names no kind.
    pub related_key: Option<KeyKind>,
}

impl FieldInfo {
    /// The field as the API shows it. The type is a word of `FieldType` (one this admin does not know is read as a short text);
    /// a field that is a relation is called by the kind of the relation.
    pub fn from_wire(f: &Field) -> FieldInfo {
        let kinds = f.meta.kind.clone().unwrap_or_default();
        let mut kind = FieldType::from_api(&f.field_type)
            .map_or("string", |t| t.api_name())
            .to_string();
        let relation = kinds.iter().find(|s| RELATIONS.contains(&s.as_str()));
        if let Some(relation) = relation {
            kind = relation.clone();
        }
        let related = f.schema.foreign_key_table.clone();
        let takes_value = field_info::core_field(&f.field, &kind, related.as_deref())
            .is_none_or(|c| c.takes_worked_out_value());
        let (choices, choice_texts) = field_info::choices_of(f);
        FieldInfo {
            field: f.field.clone(),
            label: f.meta.label.clone().unwrap_or_default(),
            kind,
            required: f.meta.required,
            readonly: f.meta.readonly,
            hidden: f.meta.hidden,
            searchable: f.meta.searchable,
            full_text: f.meta.full_text,
            unique: f.schema.is_unique,
            indexed: f.schema.is_indexed,
            primary: f.schema.is_primary_key,
            help_text: f.meta.help_text.clone(),
            choices,
            choice_texts,
            related,
            default_value: f.schema.default_value.clone(),
            control: Some(f.meta.control.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "text".into()),
            control_options: f.meta.control_options.clone(),
            format: Some(f.meta.format.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "plain".into()),
            format_options: f.meta.format_options.clone(),
            kinds,
            rights: super::FieldRights::from_wire(f),
            // A server that names no place (an older one) puts the field in the writing column, as the form always did.
            place: headla_core::Place::from_api(&f.meta.place).unwrap_or_default(),
            width: f.meta.width.as_deref().and_then(Width::from_api),
            section: f.meta.section.clone(),
            collapsible: f.meta.collapsible,
            // A link takes no value from a formula, also from one saved before it was refused (issue #1229).
            formula: f.meta.formula.clone().filter(|_| takes_value),
            rules: f
                .meta
                .rules
                .iter()
                .map(super::field_info::rule_of)
                .collect(),
            locked_by_rule: false,
            // The kind the server gives; none from a server that names none, or a kind this admin does not know (issue #1028).
            related_key: f.schema.related_key.as_deref().and_then(KeyKind::named),
        }
    }
    /// What the admin calls the field: its label, else its key written as words.
    pub fn title(&self) -> String {
        match self.label.trim() {
            "" => title_case(&self.field),
            label => label.to_string(),
        }
    }
    /// Filled in by the server (id, timestamps, user stamps).
    pub fn automatic(&self) -> bool {
        self.primary || self.kinds.iter().any(|s| !RELATIONS.contains(&s.as_str()))
    }
    /// Does the field hold many items (one-to-many, many-to-many)? It has no column: it is read from other items.
    pub fn holds_many(&self) -> bool {
        matches!(self.kind.as_str(), "o2m" | "m2m")
    }
    /// Does the field point at one item (many-to-one, one-to-one)? It holds the id of that item.
    pub fn points_at_one(&self) -> bool {
        matches!(self.kind.as_str(), "m2o" | "o2o")
    }
    /// Is the field read from other items, with no column of its own (so it can not be sorted or filtered by)?
    pub fn no_column(&self) -> bool {
        matches!(self.kind.as_str(), "o2m" | "m2m" | "o2o-inverse")
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct CollectionInfo {
    pub name: String,
    /// What the admin calls the collection (empty: its key written as words).
    pub label: String,
    /// Lucide icon name (empty = the default icon).
    pub icon: String,
    /// `#rrggbb` (empty = the default colour).
    pub color: String,
    pub description: String,
    pub is_single: bool,
    /// The ID type of the items (`uuid4`, `uuid7` or `number`; issue #286).
    pub id_type: String,
    pub title_field: Option<String>,
    /// The folder of the sidebar the collection is in (empty: on its own), and where it stands there (lower first).
    pub group: String,
    pub sort: i32,
    /// What one item and several are called (empty: the words "item" and "items"; issue #316).
    pub singular: String,
    pub plural: String,
    /// The text search configuration its long texts are searched in (`simple` or a language such as `english`; issue #293).
    pub search_language: String,
    pub fields: Vec<FieldInfo>,
    /// The indexes on several fields.
    pub indexes: Vec<Index>,
}

use headla_core::title_case;

impl CollectionInfo {
    pub fn from_wire(c: &Collection) -> CollectionInfo {
        CollectionInfo {
            name: c.collection.clone(),
            label: c.meta.label.clone().unwrap_or_default(),
            icon: c.meta.icon.clone(),
            color: c.meta.color.clone(),
            description: c.meta.description.clone(),
            is_single: c.meta.is_single,
            id_type: c.meta.id_type.clone(),
            title_field: c.meta.title_field.clone(),
            group: c.meta.group.clone().unwrap_or_default(),
            sort: i32::try_from(c.meta.sort).unwrap_or(0),
            singular: c.meta.singular.clone().unwrap_or_default(),
            plural: c.meta.plural.clone().unwrap_or_default(),
            search_language: c.meta.search_language.clone(),
            fields: vec![],
            indexes: c.indexes.clone(),
        }
    }
    /// What the admin calls the collection: its label, else its key written as words.
    pub fn title(&self) -> String {
        match self.label.trim() {
            "" => super::names::built_in_title(&self.name),
            label => super::names::label_shown(&self.name, label),
        }
    }
    /// Field used to label items of this collection: its title field, else its first short text that is not its key (the key of a
    /// text collection is a short text, issue #977).
    pub fn label_field(&self) -> Option<String> {
        let own = self.title_field.clone().filter(|f| !self.is_blocked(f));
        own.or_else(|| {
            self.readable_fields()
                .find(|f| f.kind == "string" && !f.hidden && !f.primary)
                .map(|f| f.field.clone())
        })
    }
    /// The label of a related item that came inside the value of a field (nothing when the value is not an item).
    pub fn label_of_related(&self, v: &Value) -> String {
        Item::from_value(v)
            .map(|i| self.label_of(&i))
            .unwrap_or_default()
    }
    pub fn label_of(&self, item: &Item) -> String {
        let id = item.id().map(|i| format!("#{i}")).unwrap_or_default();
        match self.label_field().map(|f| item.field(&f).clone()) {
            Some(Value::String(s)) if !s.is_empty() => s,
            Some(Value::Number(n)) => n.to_string(),
            _ => id,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Schema {
    pub collections: Vec<CollectionInfo>,
    pub counts: HashMap<String, i64>,
}

impl Schema {
    pub async fn load(st: AppState) -> Result<Schema, String> {
        let mut collections: Vec<CollectionInfo> = model_api::collections(st)
            .await?
            .iter()
            .map(CollectionInfo::from_wire)
            .collect();
        for f in model_api::fields(st).await? {
            if let Some(c) = collections.iter_mut().find(|c| c.name == f.collection) {
                c.fields.push(FieldInfo::from_wire(&f));
            }
        }
        let mut counts = HashMap::new();
        for c in collections.iter().filter(|c| !c.is_single) {
            if let Ok(n) = items_api::count(st, &c.name).await {
                counts.insert(c.name.clone(), n);
            }
        }
        Ok(Schema {
            collections,
            counts,
        })
    }
    pub fn collection(&self, name: &str) -> Option<&CollectionInfo> {
        self.collections.iter().find(|c| c.name == name)
    }
    pub fn first_collection(&self) -> Option<String> {
        // The files are no collection of the project (issue #1847): it is no first collection.
        let own = || self.collections.iter().filter(|c| c.of_project());
        own()
            .find(|c| !c.is_single)
            .or(own().next())
            .map(|c| c.name.clone())
    }
}

#[cfg(test)]
#[path = "relation_label_tests.rs"]
mod relation_label_tests;
#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "schema_names_tests.rs"]
mod names_tests;
