//! The branches of a choice that no sample takes when a formula is tried (issue #1832). An error in one would show only when an item takes
//! it, so each is tried on its own. It is refused only for an error that every value of its fields gives: `if(b != 0, a / b, 0)` stays
//! allowed, and `if(a > 0, 1, upper(a))` with a number in `a` does not.

use super::cause::{error_of_every_value, gives, resolves, Works};
use super::parts::{asks_for_the_time, children, is_logic, picks_true, ternary};
use super::tried::Samples;
use super::{context, functions, lex, ExprError, Kind};
use cel::common::ast::Expr;
use cel::{Context, IdedExpr, Value};
use serde_json::Map;
use std::collections::BTreeMap;

/// Refuse the formula when a branch that no sample takes fails with every value. A branch that reads a link refuses nothing: there is no
/// sample of what a link holds.
pub(super) fn check(formula: &IdedExpr, known: &BTreeMap<String, Kind>) -> Result<(), ExprError> {
    let samples = Samples::new(formula, known)?;
    let mut search = Search {
        no_fields: context(&[], &Map::new(), 0)?,
        untaken: vec![],
    };
    search.find(formula, gives, &samples.scopes.iter().collect::<Vec<_>>());
    let mut untaken = search.untaken;
    untaken.retain(|(branch, _)| {
        let read = branch.references();
        !samples.links().any(|link| read.has_variable(link))
    });
    error_of_every_value(&untaken, &samples.usual, &samples.fields).map_or(Ok(()), Err)
}

/// The search for the branches that no sample takes.
struct Search<'e> {
    /// The functions of the registry without any field.
    no_fields: Context<'static, 'static>,
    /// The branches found, the outer ones first, each with what it has to give.
    untaken: Vec<(&'e IdedExpr, Works)>,
}

impl<'e> Search<'e> {
    /// Add the branches below `node` that are taken in none of the `scopes`, which are those in which `node` itself is reached. A side of
    /// `&&` or `||` that the other side may skip adds none.
    fn find(&mut self, node: &'e IdedExpr, works: Works, scopes: &[&Context]) {
        let Some((condition, then, otherwise)) = ternary(node) else {
            let works = works_below(node, works);
            let parts = children(node);
            for (i, part) in parts.iter().enumerate() {
                let mut others = parts.iter().enumerate().filter(|(other, _)| *other != i);
                if !is_logic(node) || !others.any(|(_, other)| self.may_skip(node, other)) {
                    self.find(part, works, scopes);
                }
            }
            return;
        };
        self.find(condition, resolves, scopes);
        for (branch, yes) in [(then, true), (otherwise, false)] {
            let picks = |ctx: &&&Context| Value::resolve(condition, ctx) == Ok(Value::Bool(yes));
            let taken: Vec<&Context> = scopes.iter().filter(picks).copied().collect();
            if taken.is_empty() {
                self.untaken.push((branch, works));
            }
            self.find(branch, works, &taken);
        }
    }

    /// Can this side of the `logic` decide the answer, so that an error of the other side does not count? It cannot when it gives the
    /// other answer without a field and at every time. True in doubt.
    fn may_skip(&self, logic: &IdedExpr, side: &IdedExpr) -> bool {
        let never_decides = Value::Bool(!picks_true(logic));
        asks_for_the_time(side) || Value::resolve(side, &self.no_fields) != Ok(never_decides)
    }
}

/// What the parts below a node have to give when the node itself has to pass `works`. A list is an answer only when each member is one.
fn works_below(node: &IdedExpr, works: Works) -> Works {
    match &node.expr {
        Expr::List(_) => works,
        _ if takes_answers(node) => gives,
        _ => resolves,
    }
}

/// Is the node a call of a function of the registry? Those take only what a formula can give as its answer, and operators any value.
fn takes_answers(node: &IdedExpr) -> bool {
    let is_named = |name: &str| {
        functions::shared()
            .ids()
            .any(|id| lex::callable(id) == name)
    };
    matches!(&node.expr, Expr::Call(call) if is_named(&call.func_name))
}
