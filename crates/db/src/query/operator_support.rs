//! What the operator modules share: the column, the comparison steps, the wrapper that makes a negation true for a null, the list
//! operators, the range operators and the templates of the text operators.

use super::tcol;
use super::value::{boolean, element, list_of, rhs, text_value};
use headla_core::items::variables::{variable_of, VariableKind};
use headla_core::*;
use sea_query::{Condition, Expr, ExprTrait};
use serde_json::Value;

/// The column of `f` in table alias `alias`.
pub(crate) fn col(alias: &str, f: &Field) -> Expr {
    tcol(alias, &f.field)
}

/// A comparison operator: read the value of `right` for `f`, then `cmp` turns the column and the value into the
/// expression; for a null value `on_null` turns the column into the expression.
pub(crate) fn compare(
    alias: &str,
    f: &Field,
    right: &Value,
    cmp: impl FnOnce(Expr, Expr) -> Expr,
    on_null: impl FnOnce(Expr) -> Expr,
) -> ApiResult<Condition> {
    let c = col(alias, f);
    let e = match rhs(right, f)? {
        Some(v) => cmp(c, v),
        None => on_null(c),
    };
    Ok(Condition::all().add(e))
}

fn not_or_null(col: Expr, inside: Expr) -> Condition {
    Condition::any().add(col.is_null()).add(inside.not())
}

/// `inside` for the positive operator, `not_or_null(inside)` for its negation.
pub(crate) fn either(positive: bool, col: Expr, inside: Expr) -> Condition {
    if positive {
        Condition::all().add(inside)
    } else {
        not_or_null(col, inside)
    }
}

/// Is `value` a variable that matches nothing while it has no value (`auth.person` of a caller who is no person, issue #1138)?
pub(crate) fn needs_value(value: &Value) -> bool {
    variable_of(value).is_some_and(|variable| variable.matches_nothing_when_empty())
}

/// `condition`, true only while each of `needed` has a value: a negation is true for a row with no value in the column, and
/// `_contains` finds an empty element in a JSON list, so without this a caller for whom the rule names nothing would see such a row.
fn while_known(needed: Vec<Expr>, condition: Condition) -> Condition {
    if needed.is_empty() {
        return condition;
    }
    needed
        .into_iter()
        .fold(Condition::all(), |all, value| all.add(value.is_not_null()))
        .add(condition)
}

/// `_in _not_in`, with a list of values and variables of one value, or a variable that is a list (`auth.roles`).
pub(crate) fn membership(
    alias: &str,
    f: &Field,
    positive: bool,
    right: &Value,
) -> ApiResult<Condition> {
    let list = variable_of(right).filter(|variable| variable.kind() == VariableKind::List);
    let mut needed = vec![];
    let inside = if let Some(variable) = list {
        let values = super::variables::expression(variable, right)?;
        Expr::cust_with_exprs("$1::text = ANY($2)", [col(alias, f), values])
    } else {
        let mut values = vec![];
        for v in list_of(right) {
            if let Some(e) = element(&v, f)? {
                // The other values of `_in` still match without this one.
                if !positive && needs_value(&v) {
                    needed.push(e.clone());
                }
                values.push(e);
            }
        }
        if values.is_empty() {
            Expr::val(false)
        } else {
            col(alias, f).is_in(values)
        }
    };
    Ok(while_known(needed, either(positive, col(alias, f), inside)))
}

/// `_between _not_between`: two bounds, or a refusal that names the operator `id`.
pub(crate) fn range(
    alias: &str,
    f: &Field,
    right: &Value,
    (id, outside): (&str, bool),
) -> ApiResult<Condition> {
    let bounds = list_of(right);
    if bounds.len() != 2 {
        return Err(ApiError::invalid_query(format!(
            "\"{id}\" needs two values."
        )));
    }
    let a = rhs(&bounds[0], f)?.unwrap_or(Expr::cust("NULL"));
    let b = rhs(&bounds[1], f)?.unwrap_or(Expr::cust("NULL"));
    // A row beyond one bound is outside whatever the other bound is, so a missing bound has to be asked for.
    let needed = bounds
        .iter()
        .zip([&a, &b])
        .filter(|(bound, _)| outside && needs_value(bound))
        .map(|(_, value)| value.clone())
        .collect();
    let c = col(alias, f);
    let condition = Condition::all().add(if outside {
        c.not_between(a, b)
    } else {
        c.between(a, b)
    });
    Ok(while_known(needed, condition))
}

/// A text operator: the template `tpl` on the column cast to text and the value as text (`$1` and `$2`), for
/// the positive operator, or its negation. A variable of one value is compared as text too.
pub(crate) fn text(
    alias: &str,
    f: &Field,
    right: &Value,
    (positive, tpl): (bool, &'static str),
) -> ApiResult<Condition> {
    let value = text_value(right, f)?;
    let needed = needs_value(right).then(|| value.clone());
    let inside = Expr::cust_with_exprs(tpl, [col(alias, f), value]);
    let condition = either(positive, col(alias, f), inside);
    Ok(while_known(needed.into_iter().collect(), condition))
}

/// The template of `_contains`: a JSON column also matches a list that holds the text.
pub(crate) fn contains_template(f: &Field) -> &'static str {
    super::types::of(f.field_type).contains_template()
}

/// The value of an operator that takes true or false, as [`boolean`] reads one, or a refusal that names the operator `id`. Nothing
/// else counts as false: a mistyped variable would turn a row rule into its opposite (issue #1184).
pub(crate) fn true_or_false(id: &str, right: &Value) -> ApiResult<bool> {
    boolean(right).ok_or_else(|| ApiError::invalid_query(format!("\"{id}\" needs true or false.")))
}

/// `_is_empty` (`empty`) or `_not_empty`, named `id`: the column is null or an empty text, list or object, or the opposite when `right`
/// is false.
pub(crate) fn emptiness(
    alias: &str,
    f: &Field,
    right: &Value,
    (id, empty): (&str, bool),
) -> ApiResult<Condition> {
    let e = Expr::cust_with_exprs(
        "($1 IS NULL OR $1::text IN ('', '[]', '{}'))",
        [col(alias, f)],
    );
    let blank = true_or_false(id, right)? == empty;
    Ok(Condition::all().add(if blank { e } else { e.not() }))
}
