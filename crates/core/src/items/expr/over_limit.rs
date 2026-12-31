//! Is a formula that failed over a limit on text (issue #1228)? An empty field never excuses that, unlike other errors (`cause`): such
//! a write must be refused however large its texts are, and the search for the cause gives up early on large ones.
//!
//! The formula is worked out once more from its smallest parts up, each part once, so this costs no more than the formula itself. A
//! part that fails for another reason is left out, and the parts beside it are still looked at. What the engine skips is skipped here.

use super::parts::{children, is_logic, named, picks_true, replace_children, ternary};
use super::{answer_fits, convert, failed, text_limit, ExprError};
use cel::common::ast::Expr;
use cel::{Context, IdedExpr, Value};

/// The refusal when a step of the formula, or its answer, holds too much text.
pub(super) fn check(formula: &IdedExpr, ctx: &Context) -> Result<(), ExprError> {
    let given = work_out(formula, ctx)?;
    match given.map(|v| convert::from_cel(&v)) {
        Some(Ok(answer)) => answer_fits(&answer),
        _ => Ok(()),
    }
}

/// The value of a part; None when it has none for a reason that is not a limit.
fn work_out(node: &IdedExpr, ctx: &Context) -> Result<Option<Value>, ExprError> {
    if let Some((condition, then, otherwise)) = ternary(node) {
        return match work_out(condition, ctx)? {
            Some(Value::Bool(yes)) => work_out(if yes { then } else { otherwise }, ctx),
            _ => Ok(None),
        };
    }
    let parts = children(node);
    if let ([left, right], true) = (&parts[..], is_logic(node)) {
        return logic(picks_true(node), left, right, ctx);
    }
    let mut given = vec![];
    for part in parts {
        given.push(work_out(part, ctx)?);
    }
    let Some(values) = given.into_iter().collect::<Option<Vec<Value>>>() else {
        return Ok(None);
    };
    step(node, values, ctx)
}

/// `left && right`, or `left || right` when `decisive` is true: a side with that value is the answer whatever the other one does. A side
/// over the limit counts unless the other side is no yes or no: the right value in an empty field may still skip it, as in `cause`.
fn logic(
    decisive: bool,
    left: &IdedExpr,
    right: &IdedExpr,
    ctx: &Context,
) -> Result<Option<Value>, ExprError> {
    let is_decisive = |side: &Result<Option<Value>, ExprError>| matches!(side, Ok(Some(Value::Bool(b))) if *b == decisive);
    let left = work_out(left, ctx);
    if is_decisive(&left) {
        return left;
    }
    let right = work_out(right, ctx);
    if is_decisive(&right) {
        return right;
    }
    match (left, right) {
        (Ok(Some(Value::Bool(_))), side) | (side, Ok(Some(Value::Bool(_)))) => side,
        (Err(refusal), Err(_)) => Err(refusal),
        _ => Ok(None),
    }
}

/// Work one node out with the values its parts have.
fn step(node: &IdedExpr, values: Vec<Value>, ctx: &Context) -> Result<Option<Value>, ExprError> {
    let mut scope = ctx.new_inner_scope();
    let mut names = vec![];
    for (i, value) in values.into_iter().enumerate() {
        // No field has a space in its name, so this hides none.
        let name = format!("operand {i}");
        scope.add_variable_from_value(name.clone(), value);
        names.push(named(Expr::Ident(name)));
    }
    match Value::resolve(&replace_children(node, names), &scope) {
        Ok(value) => Ok(Some(value)),
        Err(e) => match failed(&e) {
            sentence if sentence == text_limit::sentence() => Err(ExprError::new(sentence)),
            _ => Ok(None),
        },
    }
}
