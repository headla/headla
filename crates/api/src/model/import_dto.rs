//! The body of `POST /model/import` (issue #459): the body of `GET /model/export`, read back into collections with their fields and
//! indexes. A field is read as `POST /fields` reads it (`field_from_json`), and then gets what an export also writes and a new field
//! does not take: its label, the delete rule of a relation, and where a relation with no column reads from. Roles, access
//! policies and grants of the export are not read.

use super::dto::field_from_json;
use headla_core::items::told;
use headla_core::model::relation_only::RELATION_ONLY;
use headla_core::model::relations::{self, DeleteRule};
use headla_core::search::words;
use headla_core::*;
use headla_services::{ImportPreview, Imported};
use headla_wire::model_import as wire;
use serde_json::Value;

/// `POST /model/import`: what the import reads of a model export.
#[derive(Debug, utoipa::ToSchema)]
pub struct ModelImportBody {
    /// The collections of the export, as `GET /model/export` writes them.
    pub collections: Vec<headla_wire::model::Collection>,
    /// The fields of every collection, in their order; a collection with none gets only its key.
    pub fields: Option<Vec<headla_wire::model::Field>>,
}

/// The collections of a model export, each with its fields (in the order of the export) and its indexes.
pub fn export_collections(b: &Value) -> ApiResult<Vec<Collection>> {
    let list = b
        .get("collections")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ApiError::field(
                "collections",
                "\"collections\" has to be the list of collections of a model export.",
            )
        })?;
    let fields: &[Value] = b
        .get("fields")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let mut out: Vec<Collection> = list.iter().map(collection_of).collect::<ApiResult<_>>()?;
    for f in fields {
        let owner = text(f, "collection").unwrap_or_default();
        let c = out
            .iter_mut()
            .find(|c| c.collection == owner)
            .ok_or_else(|| {
                ApiError::field(
                    "fields",
                    format!(
                        "A field names the collection \"{owner}\", which the export does not hold.",
                        owner = told(&owner)
                    ),
                )
            })?;
        let field = field_of(f)?;
        if field.is_pk() {
            continue;
        }
        c.fields.push(field);
    }
    Ok(out)
}

/// The text at `key` of `v`, when it is text.
fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(String::from)
}

/// One collection of the export, with no fields yet.
fn collection_of(c: &Value) -> ApiResult<Collection> {
    let meta = c.get("meta").unwrap_or(&Value::Null);
    let word = |k: &str| text(meta, k).unwrap_or_default();
    let sort = meta.get("sort").and_then(Value::as_i64).unwrap_or(0);
    let sort = i32::try_from(sort)
        .map_err(|_| ApiError::field("sort", "The place of a collection is too large."))?;
    Ok(Collection {
        collection: text(c, "collection").unwrap_or_default(),
        icon: word("icon"),
        color: word("color"),
        description: word("description"),
        label: text(meta, "label"),
        id_type: word("id_type"),
        is_single: meta
            .get("is_single")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        title_field: text(meta, "title_field"),
        group: text(meta, "group"),
        sort,
        singular: text(meta, "singular"),
        plural: text(meta, "plural"),
        search_language: word("search_language"),
        fields: vec![],
        indexes: indexes_of(c)?,
    })
}

/// The indexes on several fields that `GET /model/export` writes in each collection.
fn indexes_of(c: &Value) -> ApiResult<Vec<Index>> {
    c.get("indexes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|i| {
            serde_json::from_value::<Index>(i.clone()).map_err(|_| {
                ApiError::field(
                    "indexes",
                    "An index has a name, a list of fields and whether it is unique.",
                )
            })
        })
        .collect()
}

/// One field of the export, as it was: what `POST /fields` reads, then its label and the relation-only properties an export writes.
/// An export made before issue #1008 may hold the words switch of a field no search looks in: it is read as off, as a start stores it.
fn field_of(v: &Value) -> ApiResult<Field> {
    let schema = v.get("schema").unwrap_or(&Value::Null);
    let mut plain = v.clone();
    keep_the_target_only(&mut plain);
    if let Some(inner) = plain.get_mut("schema") {
        keep_the_target_only(inner);
    }
    if let Some(kind) = relation_type(v) {
        plain["type"] = Value::String(kind.to_string());
    }
    let mut f = field_from_json(&plain)?;
    f.full_text = f.full_text && words::allowed(&f);
    f.label = v.get("meta").and_then(|m| text(m, "label"));
    f.related_field = text(schema, "related_field");
    f.junction_collection = text(schema, "junction_collection");
    f.junction_field = text(schema, "junction_field");
    f.on_delete = delete_rule(&f, schema)?;
    Ok(f)
}

/// The type of a relation field: an export writes the type of its column (`integer`, or `alias` for a field with no column) and
/// names the relation type first in `meta.kind` (`m2o`, `o2o`, `o2m`, `m2m`, `o2o-inverse`).
fn relation_type(v: &Value) -> Option<&str> {
    let kinds = v
        .get("meta")
        .and_then(|m| m.get("kind"))
        .and_then(Value::as_array)?;
    kinds
        .iter()
        .filter_map(Value::as_str)
        .find(|k| FieldType::from_api(k).is_some_and(FieldType::is_relation))
}

/// Leave out the relation-only properties of a field body but the collection it points at: `POST /fields` refuses the others on a
/// new field, and they are read from the export after.
fn keep_the_target_only(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.retain(|k, _| k == "foreign_key_table" || !RELATION_ONLY.contains(&k.as_str()));
    }
}

/// The delete rule an export writes for a relation: None when it is the rule of the kind, refused when the kind has no such choice.
fn delete_rule(f: &Field, schema: &Value) -> ApiResult<Option<DeleteRule>> {
    let (Some(kind), Some(name)) = (relations::of(f), text(schema, "on_delete")) else {
        return Ok(None);
    };
    let rule = DeleteRule::parse(&name)
        .filter(|r| *r == kind.delete_rule() || kind.delete_rules().contains(r));
    match rule {
        Some(r) if r == kind.delete_rule() => Ok(None),
        Some(r) => Ok(Some(r)),
        None => Err(ApiError::field(
            "on_delete",
            format!(
                "\"{}\" can not have the delete rule \"{name}\".",
                told(&f.field),
                name = told(&name)
            ),
        )),
    }
}

/// The answer of an import.
pub fn imported_wire(done: Imported) -> wire::ModelImported {
    wire::ModelImported {
        collections: done.collections,
        kept: kept_wire(done.kept),
    }
}

/// The answer of a preview: its SQL, what it would change per collection, and what it would leave.
pub fn preview_wire(p: ImportPreview) -> wire::ModelImportPreview {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    wire::ModelImportPreview {
        sql: p.sql,
        changes: p
            .changes
            .into_iter()
            .map(|c| wire::ModelChange {
                collection: c.collection,
                label: c.label,
                made: c.made,
                link: c.link,
                fields: count(c.fields),
                relations: count(c.relations),
                indexes: count(c.indexes),
            })
            .collect(),
        kept: kept_wire(p.kept),
    }
}

/// The collections an import leaves, as the API shows them.
pub fn kept_wire(kept: Vec<headla_core::model::import::Kept>) -> Vec<wire::KeptCollection> {
    kept.into_iter()
        .map(|k| wire::KeptCollection {
            collection: k.collection,
            reason: k.reason,
        })
        .collect()
}

#[cfg(test)]
#[path = "import_dto_tests.rs"]
mod tests;
