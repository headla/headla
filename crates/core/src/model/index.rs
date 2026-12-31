//! Indexes (issue #222): what makes a list with a filter and a sort fast on a large collection. A field can be indexed on its own
//! (`Field::index`), and several fields can be indexed together (an [`Index`] of the collection). The rules are pure: which fields may
//! be indexed, how many, the name PostgreSQL gets, and what is refused.

use super::names::hashed_name;
use super::{Collection, Field};
use crate::error::{ApiError, ApiResult};
use crate::items::told;
use serde::{Deserialize, Serialize};

/// Most fields one index covers.
pub const MOST_FIELDS: usize = 8;

/// An index on several fields of a collection, as the data model keeps it (an index on one field is `Field::index`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    /// The name of the index in the database.
    pub name: String,
    /// The fields it covers, in order: a list that filters on the first and sorts on the second is the one it speeds up.
    pub fields: Vec<String>,
    /// No two rows may hold the same values in these fields (a `UNIQUE` index, such as the two links of a junction collection).
    #[serde(default)]
    pub unique: bool,
}

/// The name an index on `fields` of `table` gets: the words, cut to fit, and a hash of the exact table and fields, so two indexes
/// never share a name in the schema (the names of `a_b` + `c` and `a` + `b_c` read alike).
pub fn index_name(table: &str, fields: &[String]) -> String {
    let parts: Vec<&str> = std::iter::once(table)
        .chain(fields.iter().map(String::as_str))
        .collect();
    hashed_name(&parts)
}

/// May the field be indexed at all? It has a column, a type an index helps (not long text, whose values can be too large for an
/// index, and not JSON, which is only compared whole), and it is not the primary key (which is indexed already).
pub fn can_index(f: &Field) -> Result<(), String> {
    if f.is_pk() {
        return Err("The primary key is indexed already.".into());
    }
    if !f.has_column() {
        return Err("This field has no column of its own, so it cannot be indexed.".into());
    }
    if !f.field_type.indexable() {
        return Err(format!(
            "A field of type {} cannot be indexed: its values are too large or are only compared whole.",
            f.field_type.api_name()
        ));
    }
    Ok(())
}

/// The `index` option of a field: allowed for a field that may be indexed, and not for a unique one (its constraint is an index).
pub fn check_flag(f: &Field) -> ApiResult<()> {
    if !f.index {
        return Ok(());
    }
    can_index(f).map_err(|m| ApiError::field("index", m))?;
    if f.unique {
        return Err(ApiError::field(
            "index",
            "A unique field is indexed by its constraint already.",
        ));
    }
    Ok(())
}

/// A new index on `fields` of `c`: two or more fields (one is the `index` option of the field), each there once, each one that may be
/// indexed, no more than [`MOST_FIELDS`], and not the same fields in the same order as an index that exists.
pub fn check_new(c: &Collection, fields: &[String]) -> ApiResult<()> {
    if fields.len() < 2 {
        return Err(ApiError::field(
            "fields",
            "An index on several fields names at least two; index one field with its `index` option.",
        ));
    }
    if fields.len() > MOST_FIELDS {
        return Err(ApiError::field(
            "fields",
            format!("An index covers at most {MOST_FIELDS} fields."),
        ));
    }
    for (i, name) in fields.iter().enumerate() {
        if fields[..i].contains(name) {
            return Err(ApiError::field(
                "fields",
                format!("Field \"{name}\" is named twice.", name = told(name)),
            ));
        }
        let field = c.field(name).ok_or_else(|| {
            ApiError::field(
                "fields",
                format!(
                    "Field \"{name}\" doesn't exist in \"{}\".",
                    told(&c.collection),
                    name = told(name)
                ),
            )
        })?;
        can_index(field).map_err(|m| ApiError::field("fields", format!("{name}: {m}")))?;
    }
    if c.indexes.iter().any(|x| x.fields == fields) {
        return Err(ApiError::conflict(format!(
            "\"{}\" has an index on these fields already.",
            told(&c.collection)
        )));
    }
    Ok(())
}

/// The index of `c` called `name`, else the answer to a request for one that is not there.
pub fn find<'a>(c: &'a Collection, name: &str) -> ApiResult<&'a Index> {
    c.indexes
        .iter()
        .find(|x| x.name == name)
        .ok_or_else(ApiError::forbidden)
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
