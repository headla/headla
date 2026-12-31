//! Relation recipes (issue #4): the ways a person relates two collections in the data model editor, each as the
//! schema changes it makes. A recipe is a registry entry (one module in this folder with `pub static ENTRY`; the list is
//! generated from the folder by `headla-registry-build`): many-to-one adds a field to the collection that points,
//! one-to-many adds the field to the many side pointing back, many-to-many makes a junction collection with a link to each.
//! A recipe only plans: it checks the names against the data model and returns the steps, which the schema repository runs
//! in one transaction and the SQL preview prints without running. What the stored kinds are (the field type a link is, its
//! delete rule) stays in `relations`; the admin half of a recipe is `admin/src/presentation/relations/<id>`.

use super::{check_new_field, Collection, Field, Index, Snapshot};
use crate::error::{ApiError, ApiResult};
use crate::items::told;
use crate::model::relations;
use crate::presentation::Meta;
use crate::registry::{Entry, Registry};
use std::sync::OnceLock;

/// What a person asks for: the collection the relation is made from, the one it relates to, and the names it needs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RelationRequest {
    /// The collection the relation starts at (for one-to-many: the "one" side).
    pub collection: String,
    /// The collection it relates to (for one-to-many: the "many" side).
    pub related: String,
    /// The name of the field a link is stored in (many-to-one and one-to-many).
    pub field: Option<String>,
    /// The name of the junction collection (many-to-many); `<collection>_<related>` when not given.
    pub junction: Option<String>,
    /// The ID type of the junction collection (many-to-many): `uuid4` (the default), `uuid7` or `number`.
    pub junction_id_type: Option<String>,
    /// The name of the field the collection the relation starts at gets to show the other side (a one-to-many or
    /// many-to-many field, with no column). None: the relation is made without one.
    pub alias: Option<String>,
    /// A one-to-one: must the field have a value (`NOT NULL`)?
    pub required: bool,
    /// A one-to-one: what happens to the link when the target is deleted (`SET NULL`, `CASCADE`, `RESTRICT`); None: the
    /// rule of the kind.
    pub on_delete: Option<String>,
}

/// One change to the schema.
// A step is made a few times when a relation is made and never kept in numbers, so the size of the one that holds a whole collection does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum Step {
    /// A new collection with its fields (the first is the primary key).
    CreateCollection(Collection),
    /// A new field at position `sort` of a collection that exists.
    AddField {
        collection: String,
        field: Box<Field>,
        sort: i32,
    },
    /// A many-to-one field of a collection that exists becomes a one-to-one: its column gets a `UNIQUE` constraint.
    OneToOne { collection: String, field: String },
    /// An index on several fields of a collection that exists (a model import, issue #459).
    AddIndex { collection: String, index: Index },
    /// The fields of a collection that exists get this order (every field once): a model import adds the links of a new
    /// collection after it, and then puts them where the export had them (issue #459).
    OrderFields {
        collection: String,
        order: Vec<String>,
    },
}

/// The changes of a recipe, in the order they run.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub steps: Vec<Step>,
}

impl Plan {
    /// The collections the plan creates or changes, each once, in order.
    pub fn collections(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for step in &self.steps {
            let name = match step {
                Step::CreateCollection(c) => &c.collection,
                Step::AddField { collection, .. }
                | Step::OneToOne { collection, .. }
                | Step::AddIndex { collection, .. }
                | Step::OrderFields { collection, .. } => collection,
            };
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        out
    }

    /// What the activity log calls the change: the new collection, or `collection.field`.
    pub fn label(&self) -> String {
        match self.steps.first() {
            Some(Step::CreateCollection(c)) => c.collection.clone(),
            Some(Step::AddField {
                collection, field, ..
            }) => format!("{collection}.{}", field.field),
            Some(Step::OneToOne { collection, field }) => format!("{collection}.{field}"),
            Some(Step::AddIndex { collection, index }) => format!("{collection}.{}", index.name),
            Some(Step::OrderFields { collection, .. }) => collection.clone(),
            None => String::new(),
        }
    }
}

/// A way to relate two collections.
pub trait Recipe: Entry {
    /// What a person reads about it.
    fn meta(&self) -> Meta;

    /// Does it add a field to the collection it starts at? (Then the field editor can set that field's options.)
    fn adds_field_to_owner(&self) -> bool;

    /// Is it made with `POST /relations` and its own form (the names and choices it needs), rather than as a plain field of
    /// the collection (a many-to-one, which the field editor makes)?
    fn through_relations(&self) -> bool {
        true
    }

    /// Can the request name a field that shows the other side (`alias`)? [`checked_plan`] refuses the name when it can not.
    fn takes_alias(&self) -> bool {
        true
    }

    /// The changes the request asks for, or why it can not be done. Nothing is planned when any part is wrong.
    fn plan(&self, req: &RelationRequest, snap: &Snapshot) -> ApiResult<Plan>;
}

include!(concat!(env!("OUT_DIR"), "/recipes.rs"));

/// The built-in recipes, as a registry of their own.
pub fn builtin() -> Registry<dyn Recipe> {
    Registry::new(entries())
}

/// The built-in recipes as one shared value.
pub fn shared() -> &'static Registry<dyn Recipe> {
    static SHARED: OnceLock<Registry<dyn Recipe>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The recipe with this id (`m2o`, `o2m`, `m2m`).
pub fn kind(id: &str) -> Option<&'static dyn Recipe> {
    shared().get(id)
}

/// The plan of `recipe` for `req`, after refusing an alias the recipe would drop (issue #2033).
pub fn checked_plan(
    recipe: &dyn Recipe,
    req: &RelationRequest,
    snap: &Snapshot,
) -> ApiResult<Plan> {
    let named = req.alias.as_deref().is_some_and(|a| !a.trim().is_empty());
    if named && !recipe.takes_alias() {
        return Err(ApiError::not_applicable(
            "alias",
            format!(
                "\"alias\" names the field that shows the other side, and a relation of the kind \"{}\" makes none. Leave it out, or make a relation of another kind.",
                recipe.id()
            ),
        ));
    }
    recipe.plan(req, snap)
}

/// The collection called `name`, or why not.
fn existing<'a>(snap: &'a Snapshot, name: &str) -> ApiResult<&'a Collection> {
    snap.collection(name).ok_or_else(|| {
        ApiError::invalid_payload(format!(
            "Collection \"{name}\" does not exist.",
            name = told(name)
        ))
    })
}

/// The name a request must give for `what`.
fn named<'a>(given: &'a Option<String>, what: &str) -> ApiResult<&'a str> {
    match given.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => Ok(n),
        _ => Err(ApiError::field(
            "field",
            format!("Say what to call the {what}."),
        )),
    }
}

/// A link field (a many-to-one) called `name` that points at `to`.
fn link(name: &str, to: &str) -> ApiResult<Field> {
    relations::kind("m2o")
        .map(|k| k.define(name, to))
        .ok_or_else(|| ApiError::internal("the many-to-one relation kind is not registered"))
}

/// A step that adds the link `name` (pointing at `to`) to the collection `owner`, after checking it fits.
fn add_link(snap: &Snapshot, owner: &str, name: &str, to: &str) -> ApiResult<Step> {
    let c = existing(snap, owner)?;
    existing(snap, to)?;
    let field = link(name, to)?;
    check_new_field(snap, owner, &c.fields, &field)?;
    Ok(Step::AddField {
        collection: owner.to_string(),
        field: Box::new(field),
        sort: c.fields.len() as i32,
    })
}

/// The step that adds the alias `name` to `owner` (the field `make` wires), when the request asks for one. `taken` are
/// the fields the plan adds to `owner` before it.
fn add_alias(
    snap: &Snapshot,
    req: &RelationRequest,
    (kind, taken): (&str, Vec<Field>),
    wire: impl FnOnce(&mut Field),
) -> ApiResult<Option<Step>> {
    let Some(name) = req
        .alias
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    else {
        return Ok(None);
    };
    let owner = existing(snap, &req.collection)?;
    let mut field = relations::kind(kind)
        .map(|k| k.define(name, &req.related))
        .ok_or_else(|| ApiError::internal(format!("the {kind} relation kind is not registered")))?;
    wire(&mut field);
    let mut fields = owner.fields.clone();
    fields.extend(taken);
    check_new_field(snap, &req.collection, &fields, &field)?;
    Ok(Some(Step::AddField {
        collection: req.collection.clone(),
        sort: fields.len() as i32,
        field: Box::new(field),
    }))
}

#[cfg(test)]
#[path = "recipes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "alias_tests.rs"]
mod alias_tests;

#[cfg(test)]
#[path = "o2o_tests.rs"]
mod o2o_tests;

#[cfg(test)]
mod fixture_tests;
