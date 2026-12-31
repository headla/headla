//! What a model import changes, per collection (issue #459): the import dialog lists it before the person imports. Each collection
//! is named as the admin names it (its label, else its key as words; a junction with no label by the two collections it links,
//! "Events and People"), with whether it is new and how many fields, relations and indexes it gets. Fields Headla fills in itself
//! (hidden) and keys are not counted, and a collection that gets nothing is left out. A junction of a many-to-many is marked as a
//! link table, so the dialog can tell it from a collection people fill in.

use super::recipes::{Plan, Step};
use super::{title_case, Collection, Field};

/// What the import does to one collection.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change {
    pub collection: String,
    pub label: String,
    /// The collection is new; else it is there and gets only what it lacks.
    pub made: bool,
    pub fields: usize,
    pub relations: usize,
    pub indexes: usize,
    /// The collection is the junction of a many-to-many: a link table.
    pub link: bool,
}

/// The changes of `plan`, one per collection, in the order the plan first touches them; `export` names them.
pub fn changes(plan: &Plan, export: &[Collection]) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    for step in &plan.steps {
        let (collection, made) = match step {
            Step::CreateCollection(c) => (&c.collection, true),
            Step::AddField { collection, .. } | Step::AddIndex { collection, .. } => {
                (collection, false)
            }
            _ => continue,
        };
        let i = match out.iter().position(|c| &c.collection == collection) {
            Some(i) => i,
            None => {
                out.push(Change {
                    collection: collection.clone(),
                    label: label_of(collection, export),
                    made,
                    link: owner_of_junction(collection, export).is_some(),
                    ..Change::default()
                });
                out.len() - 1
            }
        };
        count(&mut out[i], step);
    }
    out.retain(|c| c.made || c.fields + c.relations + c.indexes > 0);
    out
}

/// Count what `step` gives the collection of `change`.
fn count(change: &mut Change, step: &Step) {
    match step {
        Step::CreateCollection(c) => {
            change.fields += c.fields.iter().filter(|f| !f.is_pk() && !f.hidden).count();
        }
        Step::AddField { field, .. } if field.hidden => {}
        Step::AddField { field, .. } if field.field_type.is_relation() => change.relations += 1,
        Step::AddField { .. } => change.fields += 1,
        Step::AddIndex { .. } => change.indexes += 1,
        _ => {}
    }
}

/// What the admin calls `name`: its label in the export, a junction with no label by the two collections it links, else its key as
/// words.
fn label_of(name: &str, export: &[Collection]) -> String {
    let found = export.iter().find(|c| c.collection == name);
    if let Some(label) = found
        .and_then(|c| c.label.clone())
        .filter(|l| !l.trim().is_empty())
    {
        return label;
    }
    let title = |n: &str| {
        export
            .iter()
            .find(|c| c.collection == n)
            .map_or_else(|| title_case(n), Collection::title)
    };
    owner_of_junction(name, export)
        .and_then(|(owner, f)| {
            let related = f.related_collection.as_deref()?;
            Some(format!("{} and {}", owner.title(), title(related)))
        })
        .unwrap_or_else(|| title(name))
}

/// The collection and the many-to-many field whose junction is `name`, if `name` is one.
fn owner_of_junction<'a>(
    name: &str,
    export: &'a [Collection],
) -> Option<(&'a Collection, &'a Field)> {
    export
        .iter()
        .flat_map(|c| c.fields.iter().map(move |f| (c, f)))
        .find(|(_, f)| f.junction_collection.as_deref() == Some(name))
}

#[cfg(test)]
#[path = "import_changes_tests.rs"]
mod tests;
