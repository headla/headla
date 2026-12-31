//! Keyset paging (issue #525): the condition that finds the rows after a cursor, so a deep page costs what the first page
//! costs (no `OFFSET` that reads and drops every row before it). A list sorts by its `sort` keys and then by `id`; text
//! without case, nulls first when ascending and last when descending ([`super::apply_order_in`]): a null sorts below every
//! value in both directions. The rows after the cursor's row are those greater at the first key where they differ.
//!
//! The first key also gets a bound an index can answer (`views <= 812` for `-views`). When it sorts descending from a value,
//! the rows where it is null come last and the bound leaves them out, so they are a second part read after the first
//! (`tail`), only when the first does not fill the page.

use super::{needs_column, tcol, typed_value_of, types};
use headla_core::items::told;
use headla_core::*;
use sea_query::{Condition, Expr, ExprTrait};
use serde_json::Value;

/// The conditions of a page after a cursor: the rows of `main`, then those of `tail` when there are not enough.
#[derive(Debug, Clone)]
pub struct After {
    pub main: Condition,
    pub tail: Option<Condition>,
}

/// One key of the order: what is compared, the cursor's value as the same expression (None for null), the direction.
struct Key {
    col: Expr,
    value: Option<Expr>,
    desc: bool,
}

fn refused(why: &str) -> ApiError {
    ApiError::invalid_query(format!("\"after\": {why}"))
}

/// The fields `sort` names, then `id`, each with its direction.
fn order_fields<'a>(c: &'a Collection, sort: &[String]) -> ApiResult<Vec<(&'a Field, bool)>> {
    let mut out = vec![];
    for s in sort.iter().map(String::as_str).chain(["id"]) {
        let (name, desc) = s.strip_prefix('-').map_or((s, false), |f| (f, true));
        if name.contains('.') {
            return Err(refused(&format!(
                "a list sorted by \"{name}\", a field of another collection, pages with \"page\".",
                name = told(name)
            )));
        }
        let f = c.field(name).ok_or_else(|| {
            refused(&format!(
                "there is no field \"{name}\" to page by.",
                name = told(name)
            ))
        })?;
        needs_column(f, "page by")?;
        out.push((f, desc));
    }
    Ok(out)
}

/// The place of `row` in a list sorted by `sort` (the values of [`Cursor::From`]): its value of each key, then its `id`.
pub fn place_of(c: &Collection, sort: &[String], row: &Item) -> ApiResult<Vec<Value>> {
    let values = order_fields(c, sort)?
        .iter()
        .map(|(f, _)| row.get(&f.field).cloned().unwrap_or(Value::Null))
        .collect();
    Ok(values)
}

/// The keys of the order with the cursor's values, each bound as a value of its field's type.
fn keys(c: &Collection, alias: &str, sort: &[String], values: &[Value]) -> ApiResult<Vec<Key>> {
    let fields = order_fields(c, sort)?;
    if fields.len() != values.len() {
        return Err(refused("the cursor is of a list sorted another way."));
    }
    fields
        .into_iter()
        .zip(values)
        .map(|((f, desc), v)| {
            let sql = types::of(f.field_type);
            let value = typed_value_of(f, v).map_err(|e| {
                e.or(|e| refused(&format!("the cursor does not fit the field: {e}.")))
            })?;
            Ok(Key {
                col: sql.sort_expr(tcol(alias, &f.field)),
                value: value.map(|v| sql.sort_expr(v)),
                desc,
            })
        })
        .collect()
}

/// The row is level with the cursor at this key.
fn level(k: &Key) -> Expr {
    match &k.value {
        Some(v) => k.col.clone().eq(v.clone()),
        None => k.col.clone().is_null(),
    }
}

/// The row comes after the cursor at this key; None when nothing can (descending from a null).
fn beyond(k: &Key) -> Option<Condition> {
    let col = k.col.clone();
    Some(match (&k.value, k.desc) {
        (Some(v), false) => Condition::all().add(col.gt(v.clone())),
        (None, false) => Condition::all().add(col.is_not_null()),
        (Some(v), true) => Condition::any()
            .add(col.clone().lt(v.clone()))
            .add(col.is_null()),
        (None, true) => return None,
    })
}

/// The bound of the first key, which an index on it can answer.
fn bound(k: &Key) -> Option<Expr> {
    let col = k.col.clone();
    match (&k.value, k.desc) {
        (Some(v), false) => Some(col.gte(v.clone())),
        (None, false) => None,
        (Some(v), true) => Some(col.lte(v.clone())),
        (None, true) => Some(col.is_null()),
    }
}

/// The rows of `c` after `place` (see [`place_of`]) in the order of `sort` (alias `alias`); every row when there is no place.
pub fn after(
    c: &Collection,
    alias: &str,
    sort: &[String],
    place: Option<&[Value]>,
) -> ApiResult<After> {
    let Some(values) = place else {
        order_fields(c, sort)?;
        return Ok(After {
            main: Condition::all(),
            tail: None,
        });
    };
    let keys = keys(c, alias, sort, values)?;
    let mut later = Condition::any();
    let mut any = false;
    for (i, k) in keys.iter().enumerate() {
        if let Some(step) = beyond(k) {
            let before = keys[..i]
                .iter()
                .fold(Condition::all(), |all, k| all.add(level(k)));
            later = later.add(before.add(step));
            any = true;
        }
    }
    let Some(first) = keys.first() else {
        return Err(refused("the cursor is of a list sorted another way."));
    };
    let mut main = Condition::all();
    if let Some(b) = bound(first) {
        main = main.add(b);
    }
    main = main.add(if any {
        later
    } else {
        Condition::all().add(Expr::val(false))
    });
    let tail = (first.desc && first.value.is_some())
        .then(|| Condition::all().add(first.col.clone().is_null()));
    Ok(After { main, tail })
}

#[cfg(test)]
#[path = "keyset_tests.rs"]
mod tests;
