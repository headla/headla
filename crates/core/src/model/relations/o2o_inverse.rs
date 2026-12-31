//! The `o2o-inverse` relation kind: a one-to-one, seen from the side without the key. The field has no column: the item it
//! holds is the one row of the related collection whose key field (`Field::related_field`, a `o2o`) holds the key of the
//! item. Reading gives that item (not a list); a write links it (setting its key field), unlinks it, or makes or changes
//! it, after the item is written. A target that another item already holds is refused.

use crate::items::Key;
use crate::model::relations::{Link, Phase, RelationKind, Shape};
use crate::model::types::o2o_inverse;
use crate::model::Field;
use crate::presentation::Meta;
use serde_json::Value;
use std::collections::HashMap;

crate::registry_entry! {
    /// The one-to-one kind (the side without the key).
    OneToOneInverse: "o2o-inverse", order 50
}

impl RelationKind for OneToOneInverse {
    fn meta(&self) -> Meta {
        Meta {
            label: "One-to-one (other side)",
            description: "An item shows the one item of another collection that points at it.",
            icon: "link-2",
        }
    }

    fn shape(&self) -> Shape {
        Shape::One
    }

    fn define(&self, name: &str, related: &str) -> Field {
        let mut f = Field::new(name, o2o_inverse::TYPE);
        f.related_collection = Some(related.to_string());
        f
    }

    fn exclusive(&self) -> bool {
        true
    }

    /// The one-to-one recipe starts at the collection that holds the key, which is the related one here.
    fn made_by(&self) -> (&'static str, bool) {
        ("o2o", true)
    }

    fn default_control(&self) -> &'static str {
        "linked-item"
    }

    fn phase(&self) -> Phase {
        Phase::AfterParent
    }

    /// The item is the row of the related collection that holds the key of this item.
    fn link(&self, f: &Field) -> Option<Link> {
        Link::back(f)
    }

    fn keys_value(&self, keys: &[Key]) -> Value {
        keys.first().map_or(Value::Null, |k| k.to_value())
    }

    fn attach(&self, raw: &Value, found: &HashMap<Key, Value>) -> Value {
        raw.as_array()
            .into_iter()
            .flatten()
            .find_map(|k| Key::read_value(k).and_then(|id| found.get(&id).cloned()))
            .unwrap_or(Value::Null)
    }
}
