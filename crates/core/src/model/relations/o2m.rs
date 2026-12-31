//! The `o2m` relation kind: a one-to-many seen from the "one" side. The field has no column: the items it holds are
//! the rows of the related collection whose back-pointing field (`Field::related_field`, a many-to-one) holds the
//! key of the item. A write links (sets that field on a target), unlinks (empties it), creates and updates targets,
//! after the item is written.

use crate::model::relations::{Link, Phase, RelationKind, Shape};
use crate::model::types::o2m;
use crate::model::Field;
use crate::presentation::Meta;

crate::registry_entry! {
    /// The one-to-many kind.
    OneToMany: "o2m", order 20
}

impl RelationKind for OneToMany {
    fn meta(&self) -> Meta {
        Meta {
            label: "One-to-many",
            description: "An item holds a list of items of another collection, each of which points back at it.",
            icon: "list",
        }
    }

    fn shape(&self) -> Shape {
        Shape::Many
    }

    fn define(&self, name: &str, related: &str) -> Field {
        let mut f = Field::new(name, o2m::TYPE);
        f.related_collection = Some(related.to_string());
        f
    }

    fn default_control(&self) -> &'static str {
        "list-picker"
    }

    fn phase(&self) -> Phase {
        Phase::AfterParent
    }

    /// The children are the rows of the related collection that hold the key of the item.
    fn link(&self, f: &Field) -> Option<Link> {
        Link::back(f)
    }

}
