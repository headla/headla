//! Column checks through relations (issue #302): a filter, a `sort` or an `aggregate` that goes through a relation (`{"author": {"email": …}}`,
//! `sort=author.email`) may use only the columns the caller may read in every collection on the way, and only through collections the
//! caller may read at all. Without this the answer would tell, one guess at a time, what a column the caller may not read holds.
//! [`crate::check_read_columns`] is the way in. What is refused here is answered as if it did not exist (issue #1377): a column as a missing
//! one, and a link to a collection the caller may not read as a plain value, which leads nowhere.

use crate::columns::{allowed_columns, column_forbidden};
use crate::enforcer::Access;
use headla_core::items::unknown;
use headla_core::*;
use serde_json::{Map, Value};

/// The field `name` of `c`, when it exists and the caller may read it; else refused in the words `missing`.
fn readable<'a>(
    access: &Access,
    caller: &Caller,
    c: &'a Collection,
    name: &str,
    missing: Said,
) -> ApiResult<&'a Field> {
    let (coll, missing) = (c.collection.as_str(), ApiError::InvalidQuery(missing));
    let Some(f) = c.field(name) else {
        return Err(missing);
    };
    match allowed_columns(access, caller, coll, privileges::SELECT) {
        Some(cols) if !cols.iter().any(|c| c == name) => {
            ApiError::unseen(missing, column_forbidden(name, coll).to_string())
        }
        _ => Ok(f),
    }
}

/// Where a field leads.
enum Way<'a> {
    /// It is no relation.
    Nowhere,
    /// To a collection the caller may read.
    Open(&'a str),
    /// To a collection the caller may not read, with the reason for the log.
    Closed(String),
}

fn way<'a>(access: &Access, caller: &Caller, f: &'a Field) -> Way<'a> {
    let rel = f.related_collection.as_deref();
    match rel.filter(|_| f.field_type.is_relation()) {
        None => Way::Nowhere,
        Some(rel) if access.can(caller, rel, privileges::SELECT) => Way::Open(rel),
        Some(rel) => Way::Closed(format!(
            "You don't have permission to use \"{rel}\" through \"{}\".",
            f.field
        )),
    }
}

/// A filter on `coll`: every field it names, and what it names inside a relation, level by level. What is no filter and what is nested too
/// deeply is the database layer's to refuse.
pub(crate) fn filter(
    access: &Access,
    caller: &Caller,
    coll: &str,
    f: &Value,
    depth: usize,
) -> ApiResult<()> {
    let obj = f.as_object().filter(|_| depth <= MAX_RELATION_DEPTH);
    let (Some(obj), Some(c)) = (obj, access.collection(coll)) else {
        return Ok(());
    };
    for (key, cond) in obj {
        if key == "_and" || key == "_or" {
            for sub in cond.as_array().into_iter().flatten() {
                filter(access, caller, coll, sub, depth)?;
            }
            continue;
        }
        let field = readable(access, caller, c, key, unknown::filter_key(key, coll))?;
        let entries = cond.as_object().into_iter().flatten();
        let mut nested = entries.filter(|(name, _)| !name.starts_with('_'));
        match way(access, caller, field) {
            Way::Nowhere => {}
            Way::Open(rel) => {
                for (name, right) in nested {
                    let sub = Value::Object(Map::from_iter([(name.clone(), right.clone())]));
                    filter(access, caller, rel, &sub, depth + 1)?;
                }
            }
            // A field of the closed collection is no operator of a plain value. Filtering by the key alone stays refused.
            Way::Closed(why) => {
                let named = nested.next();
                let told = named.map(|(n, _)| ApiError::invalid_query(unknown::filter_operator(n)));
                return ApiError::unseen(told.unwrap_or(ApiError::Forbidden), why);
            }
        }
    }
    Ok(())
}

/// A path such as `author.boss.email` (a key of `sort` without its `-`, or the field of an `aggregate`) from `root`. Whatever part of it is
/// refused, the answer is `words` of the whole path, as the database layer says it.
pub(crate) fn path(
    access: &Access,
    caller: &Caller,
    root: &str,
    p: &str,
    words: fn(&str) -> Said,
) -> ApiResult<()> {
    let mut coll = root;
    let mut names = p.split('.').take(MAX_RELATION_DEPTH + 2).peekable();
    while let (Some(name), Some(c)) = (names.next(), access.collection(coll)) {
        let field = readable(access, caller, c, name, words(p))?;
        if names.peek().is_none() {
            break;
        }
        match way(access, caller, field) {
            Way::Open(rel) => coll = rel,
            Way::Nowhere => return Err(ApiError::invalid_query(words(p))),
            Way::Closed(why) => return ApiError::unseen(ApiError::invalid_query(words(p)), why),
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "related_tests.rs"]
mod tests;
