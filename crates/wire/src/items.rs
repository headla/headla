//! The shapes of `/items/{collection}`: an item, and the row of an aggregate.
//!
//! The fields of an item are the fields the owner of the project defined, so their names are not known here: an item holds its fields
//! by name, and what a field holds is a JSON value of the type the collection gave it. The envelope around a list of items (with its
//! counts) is `answer::Answer`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::ops::Index;

/// One item: its fields by name (the key of the item is the field `id`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Item(pub Map<String, Value>);

impl crate::read::FromJson for Item {
    fn from_json(v: &Value) -> Result<Item, crate::read::ReadError> {
        <Map<String, Value> as crate::read::Field>::read(Some(v)).map(Item)
    }
}

impl crate::read::Field for Item {
    fn read(at: Option<&Value>) -> Result<Item, crate::read::ReadError> {
        <Map<String, Value> as crate::read::Field>::read(at).map(Item)
    }
}

/// What an absent field reads as.
static NOTHING: Value = Value::Null;

impl Item {
    /// An item that holds only its key (what a write answers when the item can no longer be read back).
    pub fn with_id(id: impl Into<Value>) -> Item {
        let mut fields = Map::new();
        fields.insert("id".into(), id.into());
        Item(fields)
    }

    /// An item from a value that is an object (a related item that came inside another item); anything else is none.
    pub fn from_value(v: &Value) -> Option<Item> {
        v.as_object().cloned().map(Item)
    }

    /// The key of the item as the text of its address: a number ("7") or a UUID (issue #286: a collection's key is either).
    pub fn id(&self) -> Option<String> {
        match self.0.get("id")? {
            Value::Number(n) => n.as_i64().map(|n| n.to_string()),
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    /// What the field holds (null when the item has no such field).
    pub fn field(&self, name: &str) -> &Value {
        self.0.get(name).unwrap_or(&NOTHING)
    }

    /// An item of these fields.
    pub fn of<'a>(fields: impl IntoIterator<Item = (&'a str, Value)>) -> Item {
        Item(
            fields
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect(),
        )
    }
}

impl Index<&str> for Item {
    type Output = Value;

    fn index(&self, name: &str) -> &Value {
        self.field(name)
    }
}

/// One row of `?aggregate[count]=*`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CountRow {
    pub count: i64,
}

crate::json_read!(CountRow { count });

/// What the caller may do with one item, beside the item in the answer to `GET /items/{collection}/{id}?rights=update,delete`
/// (issue #555): the row policies of the item decide, as before a write. A right that was not asked for is left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ItemRights {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub update: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub delete: Option<bool>,
}

crate::json_read!(ItemRights { update, delete });
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What the server answered for one item, recorded.
    const ITEM: &str = r#"{"id":7,"title":"Hello","published":true,"author":3,"tags":[1,2],"date_created":"2026-11-25T09:17:59.5+00:00"}"#;

    #[test]
    fn an_item_is_read_and_written_as_the_server_wrote_it() {
        let item: Item = serde_json::from_str(ITEM).unwrap();
        assert_eq!(item.id().as_deref(), Some("7"));
        assert_eq!(item["title"], "Hello");
        assert_eq!(item.field("tags"), &json!([1, 2]));
        assert_eq!(
            serde_json::to_value(&item).unwrap(),
            serde_json::from_str::<Value>(ITEM).unwrap()
        );
    }

    #[test]
    fn a_field_the_item_does_not_have_reads_as_null() {
        let item = Item::with_id(4);
        assert_eq!(item.id().as_deref(), Some("4"));
        // The key of a UUID collection is its text (issue #286).
        let uuid = "0190c0de-0000-7000-8000-000000000042";
        assert_eq!(Item::with_id(uuid).id().as_deref(), Some(uuid));
        assert!(item["missing"].is_null());
        assert_eq!(Item::default().id(), None);
        let made = Item::of([("id", json!(1)), ("name", json!("a"))]);
        assert_eq!(made["name"], "a");
    }

    #[test]
    fn a_related_item_is_an_item_and_a_plain_value_is_not() {
        let related = Item::from_value(&json!({"id": 2, "name": "news"}));
        assert_eq!(related.map(|i| i["name"].clone()), Some(json!("news")));
        assert_eq!(Item::from_value(&json!(2)), None);
        assert_eq!(Item::from_value(&Value::Null), None);
    }

    #[test]
    fn the_row_of_a_count_is_read_as_recorded() {
        let rows: Vec<CountRow> = serde_json::from_str(r#"[{"count":12}]"#).unwrap();
        assert_eq!(rows, vec![CountRow { count: 12 }]);
        assert_eq!(serde_json::to_string(&rows).unwrap(), r#"[{"count":12}]"#);
        // The closest test for the rights of an item (issue #555): another small shape beside the item, read as recorded.
        let rights: ItemRights = serde_json::from_str(r#"{"update":false}"#).unwrap();
        assert_eq!((rights.update, rights.delete), (Some(false), None));
        assert_eq!(
            serde_json::to_string(&rights).unwrap(),
            r#"{"update":false}"#
        );
    }
}
