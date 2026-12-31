//! The `o2m` recipe: a one-to-many. The collection on the many side gets a field that points back at the "one" side, so one
//! item of the first has many items of the second.

use super::{add_alias, add_link, link, named, Plan, Recipe, RelationRequest};
use crate::error::ApiResult;
use crate::model::Snapshot;
use crate::presentation::Meta;

crate::registry_entry! {
    /// The one-to-many recipe.
    OneToMany: "o2m", order 20
}

impl Recipe for OneToMany {
    fn meta(&self) -> Meta {
        Meta {
            label: "One-to-many",
            description: "One item has many items of another collection: each of those holds the id of the one.",
            icon: "list",
        }
    }

    fn adds_field_to_owner(&self) -> bool {
        false
    }

    fn plan(&self, req: &RelationRequest, snap: &Snapshot) -> ApiResult<Plan> {
        let name = named(&req.field, "field on the many side")?;
        let mut steps = vec![add_link(snap, &req.related, name, &req.collection)?];
        let back = link(name, &req.collection)?;
        let taken = if req.related == req.collection { vec![back] } else { vec![] };
        let wire = |f: &mut crate::model::Field| f.related_field = Some(name.to_string());
        steps.extend(add_alias(snap, req, ("o2m", taken), wire)?);
        Ok(Plan { steps })
    }
}
