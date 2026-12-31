//! A collection (one real table) and its JSON form.

use super::Field;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Collection {
    pub collection: String,
    /// Lucide icon name; empty = the default icon.
    #[serde(default)]
    pub icon: String,
    /// `#rrggbb`; empty = the default colour.
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub description: String,
    /// The name the admin shows; None: the key written as words. Only text: renaming it changes nothing else.
    #[serde(default)]
    pub label: Option<String>,
    /// The ID type of its items (`number`, `uuid4` or `uuid7`, see `model::id_types`). A collection written before ID types
    /// has `number`.
    #[serde(default = "default_id_type")]
    pub id_type: String,
    /// The collection holds exactly one item.
    #[serde(default)]
    pub is_single: bool,
    /// Field shown when an item of this collection is referenced elsewhere.
    #[serde(default)]
    pub title_field: Option<String>,
    /// The folder of the sidebar the collection is in (issue #280): a name a project makes up; none: the collection is on its own.
    #[serde(default, rename = "group_name")]
    pub group: Option<String>,
    /// Where it stands in the sidebar: lower first, then by name. A new collection comes after the others.
    #[serde(default)]
    pub sort: i32,
    /// What one item is called ("Article"); none: the admin says "item" (issue #316). Only text.
    #[serde(default, rename = "singular_name")]
    pub singular: Option<String>,
    /// What several items are called ("Articles"); none: the admin says "items".
    #[serde(default, rename = "plural_name")]
    pub plural: Option<String>,
    /// The text search configuration its long texts are searched in (issue #293, `search::language`); empty is `simple`.
    #[serde(default)]
    pub search_language: String,
    #[serde(default)]
    pub fields: Vec<Field>,
    /// The indexes on several fields (an index on one field is `Field::index`).
    #[serde(default)]
    pub indexes: Vec<super::Index>,
}

fn default_id_type() -> String {
    "number".into()
}

impl Collection {
    /// The ID type of the items, as its entry.
    pub fn id_spec(&self) -> &'static dyn super::id_types::IdTypeSpec {
        super::id_types::of(&self.id_type)
    }

    /// What the admin calls the collection: its label, else its key written as words.
    pub fn title(&self) -> String {
        self.label
            .clone()
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| title_case(&self.collection))
    }

    /// The search language as it is written into SQL: the one chosen, `simple` when none or one that is not a plain name.
    pub fn language(&self) -> &str {
        crate::search::language::or_default(&self.search_language)
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.field == name)
    }

    /// The fields a search looks at, ranks (issues #105, #29) and shows a hit's line from: the searchable fields that have a column (a hidden field
    /// whose search a person switched on included).
    pub fn searched(&self) -> impl Iterator<Item = &Field> {
        self.fields
            .iter()
            .filter(|f| f.searchable && f.has_column())
    }
}

/// `site_settings` -> `Site settings`: the words of a name, the first one in capitals (the admin writes its labels as sentences); an id is ID.
pub fn title_case(s: &str) -> String {
    let words = s
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            if w.eq_ignore_ascii_case("id") {
                "ID"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut c = words.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_group_and_the_order_come_from_the_columns_of_the_table() {
        let c: super::Collection = serde_json::from_value(serde_json::json!(
            {"collection": "posts", "group_name": "Writing", "sort": 3, "singular_name": "Post", "plural_name": "Posts"}
        ))
        .unwrap_or_default();
        assert_eq!((c.group.as_deref(), c.sort), (Some("Writing"), 3));
        assert_eq!(
            (c.singular.as_deref(), c.plural.as_deref()),
            (Some("Post"), Some("Posts"))
        );
        let plain: super::Collection =
            serde_json::from_value(serde_json::json!({"collection": "posts"})).unwrap_or_default();
        assert_eq!(plain.language(), "simple", "and searches in no language");
        assert_eq!(
            (plain.group, plain.sort, plain.singular, plain.plural),
            (None, 0, None, None),
            "a snapshot without them still reads"
        );
        let english: super::Collection = serde_json::from_value(
            serde_json::json!({"collection": "posts", "search_language": "english"}),
        )
        .unwrap_or_default();
        assert_eq!(english.language(), "english");
    }

    #[test]
    fn only_searchable_fields_with_a_column_are_searched() {
        use crate::model::types::{o2m, string};
        use crate::model::Field;
        let mut off = Field::new("token", string::TYPE);
        off.searchable = false;
        let mut list = Field::new("comments", o2m::TYPE);
        list.searchable = true;
        let c = super::Collection {
            collection: "posts".into(),
            fields: vec![Field::new("title", string::TYPE), off, list],
            ..Default::default()
        };
        let names: Vec<&str> = c.searched().map(|f| f.field.as_str()).collect();
        assert_eq!(
            names,
            vec!["title"],
            "not the switched-off field, not the list without a column"
        );
    }

    #[test]
    fn title_case_words() {
        assert_eq!(super::title_case("site_settings"), "Site settings");
        assert_eq!(super::title_case("_a__b"), "A b");
        // An id is ID (issue #339), also in the name of a link.
        assert_eq!(super::title_case("id"), "ID");
        assert_eq!(super::title_case("user_id"), "User ID");
        assert_eq!(super::title_case("identity"), "Identity");
    }
}
