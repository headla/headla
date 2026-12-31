//! What deleting a collection or a field loses, in words, for the confirmation (issue #4): the items, the fields and the links
//! that point at it. Worked out from the schema the admin already holds, so the person is told before, not after.

use crate::app::state::Schema;
use crate::i18n::{isolate, t};

/// The relation fields of other collections that point at `name`, as `collection.field`.
fn pointing_at(schema: &Schema, name: &str) -> Vec<String> {
    schema
        .collections
        .iter()
        .filter(|c| c.name != name)
        .flat_map(|c| {
            c.fields
                .iter()
                .filter(|f| f.related.as_deref() == Some(name))
                .map(|f| format!("{}.{}", c.name, f.field))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// What is lost when the collection `name` is deleted.
pub fn collection_loss(schema: &Schema, name: &str) -> Vec<String> {
    let Some(c) = schema.collection(name) else {
        return vec![];
    };
    let mut out = vec![];
    if c.is_single {
        out.push(t!("model-model-its-one-item-will-be").to_string());
    } else {
        let n = schema.counts.get(name).copied().unwrap_or(0);
        out.push(t!("model-loss-items-deleted", count = n));
    }
    let fields = c.fields.len() as i64;
    out.push(t!("model-loss-fields-removed", count = fields));
    for link in pointing_at(schema, name) {
        out.push(t!("model-loss-link-lost", link = isolate(&link)));
    }
    out.push(t!("model-model-it-cannot-be-undone").to_string());
    out
}

/// What is lost when the field `field` of `coll` is deleted.
pub fn field_loss(schema: &Schema, coll: &str, field: &str) -> Vec<String> {
    let Some(c) = schema.collection(coll) else {
        return vec![];
    };
    let mut out = vec![];
    let n = if c.is_single {
        1
    } else {
        schema.counts.get(coll).copied().unwrap_or(0)
    };
    out.push(t!(
        "model-loss-values-lost",
        coll = isolate(coll),
        field = isolate(field),
        count = n
    ));
    if let Some(target) = c
        .fields
        .iter()
        .find(|f| f.field == field)
        .and_then(|f| f.related.as_ref())
    {
        out.push(t!(
            "model-model-link-to-is-removed-items",
            target = isolate(target)
        ));
    }
    out.push(t!("model-model-it-cannot-be-undone").to_string());
    out
}

#[cfg(test)]
#[path = "loss_tests.rs"]
mod tests;
