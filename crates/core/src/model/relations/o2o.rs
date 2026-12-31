//! The `o2o` relation kind: a one-to-one, seen from the side that holds the key. The field holds the id of one item of
//! another collection, with a foreign key and a `UNIQUE` constraint, so the database itself refuses a second item that
//! takes a target that is already linked. A written object makes or changes the target before the item is written.

use crate::model::relations::{DeleteRule, Phase, RelationKind, Shape};
use crate::model::types::o2o;
use crate::model::Field;
use crate::presentation::Meta;

crate::registry_entry! {
    /// The one-to-one kind (the side with the key).
    OneToOne: "o2o", order 40
}

impl RelationKind for OneToOne {
    fn meta(&self) -> Meta {
        Meta {
            label: "One-to-one",
            description: "Each item points at one item of another collection, and each of those is pointed at by one item at most.",
            icon: "link-2",
        }
    }

    fn shape(&self) -> Shape {
        Shape::One
    }

    fn define(&self, name: &str, related: &str) -> Field {
        let mut f = Field::new(name, o2o::TYPE);
        f.related_collection = Some(related.to_string());
        f.unique = true;
        f
    }

    fn delete_rules(&self) -> &'static [DeleteRule] {
        &[DeleteRule::SetNull, DeleteRule::Cascade, DeleteRule::Restrict]
    }

    fn exclusive(&self) -> bool {
        true
    }

    fn default_control(&self) -> &'static str {
        "linked-item"
    }

    fn phase(&self) -> Phase {
        Phase::BeforeParent
    }

}
