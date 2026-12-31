//! The `m2m` relation kind: a many-to-many. The field has no column: the items it holds are
//! the ones a junction collection links to the item (`Field::junction_collection`, with a field for each end). A
//! write links (adds a junction row), unlinks (removes it), creates and updates targets, after the item is written.

use crate::model::relations::{Link, Phase, RelationKind, Shape};
use crate::model::types::m2m;
use crate::model::Field;
use crate::presentation::Meta;

crate::registry_entry! {
    /// The many-to-many kind.
    ManyToMany: "m2m", order 30
}

impl RelationKind for ManyToMany {
    fn meta(&self) -> Meta {
        Meta {
            label: "Many-to-many",
            description: "Items of two collections link to each other through a junction collection; an item holds a list of the ones it links to.",
            icon: "git-merge",
        }
    }

    fn shape(&self) -> Shape {
        Shape::Many
    }

    fn define(&self, name: &str, related: &str) -> Field {
        let mut f = Field::new(name, m2m::TYPE);
        f.related_collection = Some(related.to_string());
        f
    }

    fn default_control(&self) -> &'static str {
        "tag-picker"
    }

    fn phase(&self) -> Phase {
        Phase::AfterParent
    }

    /// The links are the junction rows that hold the key of the item.
    fn link(&self, f: &Field) -> Option<Link> {
        f.related_collection.as_ref()?;
        Some(Link {
            collection: f.junction_collection.clone()?,
            owner: f.junction_field.clone()?,
            target: f.related_field.clone()?,
            direct: false,
        })
    }

}
