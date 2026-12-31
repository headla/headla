//! The `m2o` recipe: a many-to-one. The collection that points gets a field that holds the id of one item of the other.

use super::{add_link, named, Plan, Recipe, RelationRequest};
use crate::error::ApiResult;
use crate::model::Snapshot;
use crate::presentation::Meta;

crate::registry_entry! {
    /// The many-to-one recipe.
    ManyToOne: "m2o", order 10
}

impl Recipe for ManyToOne {
    fn meta(&self) -> Meta {
        Meta {
            label: "Many-to-one",
            description: "Each item points at one item of another collection: a field holds its id.",
            icon: "link",
        }
    }

    fn adds_field_to_owner(&self) -> bool {
        true
    }

    fn through_relations(&self) -> bool {
        false
    }

    fn takes_alias(&self) -> bool {
        false
    }

    fn plan(&self, req: &RelationRequest, snap: &Snapshot) -> ApiResult<Plan> {
        let name = named(&req.field, "field")?;
        Ok(Plan {
            steps: vec![add_link(snap, &req.collection, name, &req.related)?],
        })
    }
}
