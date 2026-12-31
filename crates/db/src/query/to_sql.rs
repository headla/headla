//! A whole filter object (with `_and`, `_or` and relational filters) as one condition.

use super::operator::operator;
use super::{needs_column, tcol};
use headla_core::items::unknown;
use headla_core::*;
use sea_query::{Alias, Condition, Expr, ExprTrait, Query, SelectStatement};
use serde_json::{Map, Value};

/// `_and` / `_or`: each element is a filter on the same collection.
fn group(
    snap: &Snapshot,
    coll: &str,
    alias: &str,
    key: &str,
    cond: &Value,
    depth: usize,
) -> ApiResult<Option<Condition>> {
    let list = cond
        .as_array()
        .ok_or_else(|| ApiError::invalid_query(format!("\"{key}\" needs an array.")))?;
    let mut g = if key == "_and" {
        Condition::all()
    } else {
        Condition::any()
    };
    for s in list {
        g = g.add(filter_cond(snap, coll, alias, s, depth)?);
    }
    Ok((!list.is_empty()).then_some(g))
}

/// `{"author": {"name": {"_eq": "…"}}}`: the id is in a filtered subquery.
fn relational(
    snap: &Snapshot,
    alias: &str,
    f: &Field,
    key: &str,
    right: &Value,
    depth: usize,
) -> ApiResult<Condition> {
    let rel = f.related_collection.clone().unwrap_or_default();
    let inner_alias = format!("t{}", depth + 1);
    let mut sub = Map::new();
    sub.insert(key.to_string(), right.clone());
    let inner = filter_cond(snap, &rel, &inner_alias, &Value::Object(sub), depth + 1)?;
    let select: SelectStatement = Query::select()
        .expr(tcol(&inner_alias, "id"))
        .from_as(Alias::new(rel.as_str()), Alias::new(inner_alias.as_str()))
        .cond_where(inner)
        .to_owned();
    Ok(Condition::all().add(tcol(alias, &f.field).in_subquery(select)))
}

/// The conditions for one field: operators, or a relational filter on a relation.
fn field_cond(
    snap: &Snapshot,
    c: &Collection,
    alias: &str,
    field: &str,
    cond: &Value,
    depth: usize,
) -> ApiResult<Condition> {
    let missing = || ApiError::invalid_query(unknown::filter_key(field, &c.collection));
    let f = c.field(field).ok_or_else(missing)?;
    needs_column(f, "filter by")?;
    let ops: Map<String, Value> = match cond {
        Value::Object(o) => o.clone(),
        other => Map::from_iter([("_eq".to_string(), other.clone())]),
    };
    let mut all = Condition::all();
    for (op, right) in &ops {
        all = all.add(if op.starts_with('_') {
            operator(alias, f, op, right)?
        } else if f.field_type.is_relation() {
            relational(snap, alias, f, op, right, depth)?
        } else {
            return Err(ApiError::invalid_query(unknown::filter_operator(op)));
        });
    }
    Ok(all)
}

/// Compile a filter object into a condition over table alias `alias`.
pub fn filter_cond(
    snap: &Snapshot,
    coll: &str,
    alias: &str,
    filter: &Value,
    depth: usize,
) -> ApiResult<Condition> {
    if depth > MAX_RELATION_DEPTH {
        return Err(ApiError::invalid_query("Filter is nested too deeply."));
    }
    let obj = match filter {
        Value::Object(o) => o,
        Value::Null => return Ok(Condition::all()),
        _ => return Err(ApiError::invalid_query("A filter has to be an object.")),
    };
    let c = snap.collection(coll).ok_or_else(ApiError::forbidden)?;
    let mut all = Condition::all();
    for (key, cond) in obj {
        match key.as_str() {
            "_and" | "_or" => {
                if let Some(g) = group(snap, coll, alias, key, cond, depth)? {
                    all = all.add(g);
                }
            }
            field => all = all.add(field_cond(snap, c, alias, field, cond, depth)?),
        }
    }
    Ok(all)
}

/// A condition as SQL text with values written in by sea-query (escaped), for
/// `CREATE POLICY`, which can't take bound parameters.
pub fn render_condition(cond: Condition) -> String {
    let text = Query::select()
        .expr(Expr::cust("1"))
        .cond_where(cond)
        .to_owned()
        .to_string(sea_query::PostgresQueryBuilder);
    match text.split_once(" WHERE ") {
        Some((_, w)) => w.to_string(),
        None => "TRUE".to_string(),
    }
}

/// A filter as SQL text, for `CREATE POLICY`. Columns are qualified with the table name.
pub fn condition_sql(snap: &Snapshot, coll: &str, filter: &Value) -> ApiResult<String> {
    Ok(render_condition(filter_cond(snap, coll, coll, filter, 0)?))
}
