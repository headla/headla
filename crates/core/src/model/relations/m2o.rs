//! The `m2o` relation kind: a many-to-one. The field holds the id of one item of another collection; the
//! database keeps it with a foreign key that sets the field to empty when the target is deleted.

use crate::model::relations::{Nested, Phase, RelationKind, Shape};
use crate::model::types::m2o;
use crate::model::Field;
use crate::presentation::Meta;
use serde_json::Value;

crate::registry_entry! {
    /// The many-to-one kind.
    ManyToOne: "m2o", order 10
}

impl RelationKind for ManyToOne {
    fn meta(&self) -> Meta {
        Meta {
            label: "Many-to-one",
            description: "Each item points at one item of another collection.",
            icon: "link",
        }
    }

    fn shape(&self) -> Shape {
        Shape::One
    }

    fn define(&self, name: &str, related: &str) -> Field {
        let mut f = Field::new(name, m2o::TYPE);
        f.related_collection = Some(related.to_string());
        f
    }

    fn default_control(&self) -> &'static str {
        "relation"
    }

    fn phase(&self) -> Phase {
        Phase::BeforeParent
    }

    /// A key links, a null unlinks; an object (a nested item) is not written through the relation yet, so it
    /// is left to the value check, which refuses it.
    fn parse_nested(&self, value: &Value) -> Result<Nested, String> {
        Ok(match value {
            Value::Null => Nested {
                unlink: vec![Value::Null],
                ..Nested::default()
            },
            Value::Object(_) => Nested::default(),
            key => Nested {
                link: vec![key.clone()],
                ..Nested::default()
            },
        })
    }

}
