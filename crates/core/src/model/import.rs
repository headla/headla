//! Model import (issue #459): the plan that reads the collections of a model export (`GET /model/export`) back into a project.
//! Only what the project lacks is made: a new collection with its fields, a missing field of a collection that is there, and the
//! indexes on several fields. Each collection keeps its ID type, and one with none is a number collection (exports made before ID
//! types). A collection that exists with another ID type is reported and left as it is, and so is an index that the project has on
//! the same fields but unique where the export's is plain, or the other way round. Everything is checked as `POST
//! /collections`, `POST /fields` and `POST /indexes` check it, and a wrong part anywhere plans nothing.
//!
//! The order makes every reference resolvable: first each new collection with its key and its plain fields, then the relations that
//! have a column (a collection they point at is there by then, even one that points at itself or at a collection that points back),
//! then the relation fields with no column (they read the columns of the links), then the indexes, and last the order of the fields of
//! each new collection that got a field after it was made, as the export had it.

use super::index::{check_new, index_name};
use super::recipes::{Plan, Step};
use super::{check_collection_name, check_new_field, check_system_collection};
use super::{id_types, set_link_keys};
use super::{Collection, Field, Index, Snapshot};
use crate::error::ApiResult;
use crate::items::rules::check_change;
use crate::presentation::check_field;

/// The ID type of a collection of an export that names none: exports made before ID types held only number collections.
pub const BEFORE_ID_TYPES: &str = "number";

/// A collection of the export that the import leaves as it is, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub collection: String,
    pub reason: String,
}

/// What an import does: the steps it runs in one transaction, and the collections it reports and leaves.
#[derive(Debug, Default)]
pub struct Import {
    pub plan: Plan,
    pub kept: Vec<Kept>,
}

/// The steps that come after the new collections, gathered while they are planned.
#[derive(Default)]
struct Later {
    links: Vec<(String, Field)>,
    no_column: Vec<(String, Field)>,
    indexes: Vec<(String, Index)>,
    orders: Vec<(String, Vec<String>)>,
}

/// The import of `export` into the project `snap` describes, or the first thing that is wrong.
pub fn plan(export: &[Collection], snap: &Snapshot) -> ApiResult<Import> {
    let mut work = snap.clone();
    let mut out = Import::default();
    let mut later = Later::default();
    for c in export {
        let id_type = id_types::chosen(&c.id_type, BEFORE_ID_TYPES)?;
        match snap.collection(&c.collection) {
            Some(have) if have.id_type != id_type => out.kept.push(Kept {
                collection: c.collection.clone(),
                reason: format!(
                    "\"{}\" has the ID type {} in this project and {id_type} in the export, so it is left as it is.",
                    c.collection, have.id_type
                ),
            }),
            Some(have) => out.kept.extend(missing_parts(c, have, &mut later)),
            None => {
                let made = new_collection(c, id_type, &work, &mut later)?;
                work.collections.push(made.clone());
                out.plan.steps.push(Step::CreateCollection(made));
            }
        }
    }
    let Later {
        links,
        no_column,
        indexes,
        orders,
    } = later;
    for (coll, f) in links.into_iter().chain(no_column) {
        out.plan.steps.push(add_field(&mut work, &coll, f)?);
    }
    for (coll, index) in indexes {
        out.plan.steps.push(add_index(&mut work, &coll, index)?);
    }
    out.plan.steps.extend(
        orders
            .into_iter()
            .map(|(collection, order)| Step::OrderFields { collection, order }),
    );
    // The formulas and rules of what is imported are checked against the model as it will be, like those of a field made by hand.
    for c in export {
        if let Some(made) = work.collection(&c.collection) {
            let had = snap.collection(&c.collection);
            let new = made.fields.iter().map(|f| f.field.as_str());
            let new: Vec<&str> = new
                .filter(|f| had.is_none_or(|h| h.field(f).is_none()))
                .collect();
            check_change(made, &new)?;
        }
    }
    Ok(out)
}

/// Is the field made after the collections: a relation, which needs the collection it points at?
fn waits(f: &Field) -> bool {
    f.field_type.is_relation()
}

/// Put a field that waits in the list it waits in: a link with a column, or a field that reads the columns of links.
fn wait(later: &mut Later, coll: &str, f: &Field) {
    let list = if f.has_column() {
        &mut later.links
    } else {
        &mut later.no_column
    };
    list.push((coll.to_string(), f.clone()));
}

/// A new collection with its key and its plain fields, checked; its relations and indexes wait in `later`.
fn new_collection(
    c: &Collection,
    id_type: String,
    work: &Snapshot,
    later: &mut Later,
) -> ApiResult<Collection> {
    if c.collection == crate::files::COLLECTION {
        check_system_collection(work, &c.collection)?;
    } else {
        check_collection_name(work, &c.collection)?;
    }
    id_types::check_single(&c.collection, c.is_single, &id_type)?;
    let mut fields = vec![Field::primary_key_for(&id_type)];
    for f in c.fields.iter().filter(|f| !f.is_pk()) {
        if waits(f) {
            wait(later, &c.collection, f);
            continue;
        }
        check_new_field(work, &c.collection, &fields, f)?;
        fields.push(check_field(f)?);
    }
    let order: Vec<String> = c.fields.iter().map(|f| f.field.clone()).collect();
    if c.fields.iter().any(waits) {
        let with_key =
            std::iter::once("id".to_string()).chain(order.into_iter().filter(|n| n != "id"));
        later
            .orders
            .push((c.collection.clone(), with_key.collect()));
    }
    later
        .indexes
        .extend(c.indexes.iter().map(|i| (c.collection.clone(), i.clone())));
    Ok(Collection {
        id_type,
        fields,
        indexes: vec![],
        ..c.clone()
    })
}

/// The fields and indexes of `c` that the collection `have` of the project lacks. An index on the same fields that is unique in one
/// and plain in the other is not made (the project keeps its own) and is reported, so a later export that differs is never a surprise.
fn missing_parts(c: &Collection, have: &Collection, later: &mut Later) -> Vec<Kept> {
    for f in c.fields.iter().filter(|f| have.field(&f.field).is_none()) {
        wait(later, &c.collection, f);
    }
    let mut kept = Vec::new();
    for i in &c.indexes {
        match have.indexes.iter().find(|h| h.fields == i.fields) {
            None => later.indexes.push((c.collection.clone(), i.clone())),
            Some(h) if h.unique != i.unique => kept.push(Kept {
                collection: c.collection.clone(),
                reason: format!(
                    "\"{}\" has a {} index on {} in this project and a {} one in the export, so that index is left as it is.",
                    c.collection,
                    kind_of(h),
                    i.fields.join(", "),
                    kind_of(i)
                ),
            }),
            Some(_) => {}
        }
    }
    kept
}

/// An index in words: unique or plain.
fn kind_of(i: &Index) -> &'static str {
    if i.unique {
        "unique"
    } else {
        "plain"
    }
}

/// The step that adds `f` to `coll`, checked against the project as the steps before leave it.
fn add_field(work: &mut Snapshot, coll: &str, f: Field) -> ApiResult<Step> {
    let have = work
        .collection(coll)
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    check_new_field(work, coll, &have, &f)?;
    let mut field = check_field(&f)?;
    let kinds: Vec<(String, id_types::KeyKind)> = work
        .collections
        .iter()
        .map(|c| (c.collection.clone(), c.id_spec().key_kind()))
        .collect();
    set_link_keys(std::slice::from_mut(&mut field), &|n| {
        kinds.iter().find(|(c, _)| c == n).map(|(_, k)| *k)
    });
    if let Some(c) = work.collections.iter_mut().find(|c| c.collection == coll) {
        c.fields.push(field.clone());
    }
    Ok(Step::AddField {
        collection: coll.to_string(),
        sort: have.len() as i32,
        field: Box::new(field),
    })
}

/// The step that makes `index` on `coll`, checked as `POST /indexes` checks it, under the name the project gives it.
fn add_index(work: &mut Snapshot, coll: &str, index: Index) -> ApiResult<Step> {
    let c = work
        .collections
        .iter_mut()
        .find(|c| c.collection == coll)
        .ok_or_else(|| {
            crate::error::ApiError::internal(format!(
                "The import planned an index on \"{coll}\", which it does not hold."
            ))
        })?;
    check_new(c, &index.fields)?;
    let index = Index {
        name: index_name(coll, &index.fields),
        ..index
    };
    c.indexes.push(index.clone());
    Ok(Step::AddIndex {
        collection: coll.to_string(),
        index,
    })
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "import_rules_tests.rs"]
mod rules_tests;
