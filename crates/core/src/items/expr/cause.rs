//! Why a formula failed: because a field it reads is empty, or for a reason of its own (issue #1036). An empty field gives an empty
//! answer; every other error is reported, also when some field happens to be empty.
//!
//! The formula is read again from the part that failed down to its operands. An error is reported only when it is certain that the
//! part fails with every value of the empty fields (`round(b, 99)`): a wrongly reported error refuses every write of the item, an
//! empty answer refuses none. So each operand that reads an empty field is tried with several values of the type it can have, and
//! where samples cannot tell (a text built from the field, a key or a branch it picks) the empty field counts as the cause.
//!
//! A part that reads no empty field and fails has an error of its own, also in a branch that an empty field picked. One exception: a side
//! of `&&` or `||` does not count while the other side is no yes or no because of an empty field, since the right answer there would skip it.
//!
//! The search has a limit (`effort`). When it is reached, the empty field counts as the cause.
//!
//! [`error_of_every_value`] asks the same of a part when its fields hold samples of their kinds (issue #1832): does it fail with all of them,
//! and with any of the fields empty while the others hold a value? That search runs at one made-up moment, so a part that asks for the time
//! can have another value later, and an error of its own is in doubt.

use super::effort::{read_by, size, Effort};
use super::parts::{
    asks_for_the_time, children, is_logic, named, operands, picker, replace_children, ternary,
};
use super::place::Place;
use super::{convert, failed, outcome, ExprError, Kind};
use cel::common::ast::{operators, Expr};
use cel::{Context, IdedExpr, Value};

/// The error of the formula `node` that no empty field caused, the innermost one first; None when it works or fails only because
/// one of the `empty` fields is empty. Each empty field comes with the kind of value it holds when it has one.
pub(super) fn own_error(
    node: &IdedExpr,
    ctx: &Context,
    empty: &[(&str, Kind)],
) -> Option<ExprError> {
    let cause = Cause {
        ctx,
        empty,
        sampled: false,
        settled: true,
        effort: &Effort::new(),
    };
    cause.own(node, gives)
}

/// The first error of the `parts` that is certain with every value of the `fields`. In `ctx` each field holds a usual value of its kind,
/// or none when it can hold any. One limit holds for the search in all the parts together.
pub(super) fn error_of_every_value(
    parts: &[(&IdedExpr, Works)],
    ctx: &Context,
    fields: &[(&str, Kind)],
) -> Option<ExprError> {
    let cause = Cause {
        ctx,
        empty: fields,
        sampled: true,
        settled: false,
        effort: &Effort::new(),
    };
    parts
        .iter()
        .find_map(|(part, works)| cause.own(part, *works))
}

/// Does a part work in a scope? The whole formula has to give an answer ([`gives`]), an operand any value of the engine ([`resolves`]).
pub(super) type Works = fn(&IdedExpr, &Context) -> Result<(), ExprError>;

pub(super) fn gives(node: &IdedExpr, ctx: &Context) -> Result<(), ExprError> {
    outcome(node, ctx).map(drop)
}

pub(super) fn resolves(node: &IdedExpr, ctx: &Context) -> Result<(), ExprError> {
    let given = Value::resolve(node, ctx).map(drop);
    given.map_err(|e| ExprError::new(failed(&e)))
}

struct Cause<'a> {
    ctx: &'a Context<'a, 'a>,
    empty: &'a [(&'a str, Kind)],
    /// The fields of `empty` hold samples of their kinds now, so a text made from one is tried with other texts.
    sampled: bool,
    /// It is settled which fields are empty. Else an error counts only when it stays with any of the `empty` ones left empty.
    settled: bool,
    effort: &'a Effort,
}

impl Cause<'_> {
    fn own(&self, node: &IdedExpr, works: Works) -> Option<ExprError> {
        let pays = self.pays_for(node);
        if !pays && self.can_change(node) {
            return None;
        }
        let error = works(node, self.ctx).err()?;
        if !pays {
            // It cannot change, so the error is its own. Only which part of it failed is not looked for.
            return Some(error);
        }
        if let Some(branch) = self.branch(node) {
            return self.own(branch, works);
        }
        let operands = operands(node);
        // An operand that fails without an error of its own is missing because of an empty field, so it counts as empty itself.
        self.own_below(node, &operands).or_else(|| {
            let fails =
                !self.can_work(node, &operands, works) && self.fails_with_empty(node, works);
            fails.then_some(error)
        })
    }

    /// Does the part keep an error of its own whichever of the fields it reads are empty, while the others hold a value? Every choice of
    /// them is tried; when the search reaches its limit, the answer is no.
    fn fails_with_empty(&self, node: &IdedExpr, works: Works) -> bool {
        if self.settled {
            return true;
        }
        let read = node.references();
        let (read, _): (Vec<_>, Vec<_>) = self
            .empty
            .iter()
            .partition(|(name, _)| read.has_variable(name));
        // Each number is one choice, a bit for each field. The search ends long before the numbers do.
        let mut choices = 1..1_u64 << read.len().min(63);
        choices.all(|choice| {
            let mut scope = self.ctx.new_inner_scope();
            let mut filled = vec![];
            for (i, (name, kind)) in (0..).zip(&read) {
                if choice.checked_shr(i).unwrap_or(0) % 2 == 1 {
                    scope.add_variable_from_value(name.to_string(), Value::Null);
                } else {
                    filled.push((*name, *kind));
                }
            }
            let cause = Cause {
                ctx: &scope,
                empty: &filled,
                sampled: true,
                settled: true,
                effort: self.effort,
            };
            cause.own(node, works).is_some()
        })
    }

    /// The error of its own that an operand has, the first one. The error of a side that the other side may still skip does not count
    /// as its own.
    fn own_below(&self, node: &IdedExpr, operands: &[&IdedExpr]) -> Option<ExprError> {
        let own: Vec<_> = operands.iter().map(|o| self.own(o, resolves)).collect();
        let skips =
            |(side, own): (&&IdedExpr, &Option<ExprError>)| own.is_none() && self.is_open(side);
        if is_logic(node) && operands.iter().zip(&own).any(skips) {
            return None;
        }
        own.into_iter().flatten().next()
    }

    /// Is this side of `&&` or `||` no yes or no now, and could it be one with a value in the empty fields? With samples in the fields,
    /// a side that is one can be the other one with another value or at another time.
    fn is_open(&self, side: &IdedExpr) -> bool {
        let decided = || matches!(Value::resolve(side, self.ctx), Ok(Value::Bool(_)));
        self.can_change(side) && (self.sampled || !decided())
    }

    /// Pay for working the part out; false when the search has reached its limit.
    fn pays_for(&self, part: &IdedExpr) -> bool {
        self.effort.pays(read_by(part, self.ctx))
    }

    /// The branch a ternary takes; None for every other part, and for a condition that is not a yes or no.
    fn branch<'e>(&self, node: &'e IdedExpr) -> Option<&'e IdedExpr> {
        let (condition, then, otherwise) = ternary(node)?;
        match Value::resolve(condition, self.ctx) {
            Ok(Value::Bool(yes)) => Some(if yes { then } else { otherwise }),
            _ => None,
        }
    }

    /// Could the part work with some value in the empty fields, or at another time? True in doubt.
    fn can_work(&self, node: &IdedExpr, operands: &[&IdedExpr], works: Works) -> bool {
        if !self.can_change(node) {
            return false;
        }
        if self.is_timed(node) || !self.pays_for(node) {
            return true;
        }
        match (&node.expr, operands) {
            (Expr::Call(call), [list, key]) if call.func_name == operators::INDEX => {
                !self.is_past_the_end(node, list, key)
            }
            (Expr::Call(_), _) if ternary(node).is_none() => {
                operands.iter().any(|o| self.is_undecided(o))
                    || self.try_samples(node, operands, works)
            }
            (Expr::List(_), _) => self.try_samples(node, operands, works),
            _ => true,
        }
    }

    /// A list that is written out has the same length whatever the fields hold, so a place it does not have stays missing.
    fn is_past_the_end(&self, node: &IdedExpr, list: &IdedExpr, key: &IdedExpr) -> bool {
        matches!(list.expr, Expr::List(_))
            && !self.reads_empty(key)
            && Value::resolve(list, self.ctx).is_ok()
            && Value::resolve(node, self.ctx).is_err()
    }

    /// A text or a map built from an empty field: only the right one helps, which no sample is. One of a field that holds a sample is
    /// decided: the functions ask for any text, a number or a date, and the samples have each of them; none takes a map.
    fn is_undecided(&self, part: &IdedExpr) -> bool {
        let built = |v| matches!(v, Value::String(_) | Value::Map(_));
        !self.sampled && self.reads_empty(part) && Value::resolve(part, self.ctx).is_ok_and(built)
    }

    /// Does the part work with a sample in place of every operand that reads an empty field? An operand takes the types it has now
    /// and with a value in the empty fields. True as well when the search reaches its limit.
    fn try_samples(&self, node: &IdedExpr, operands: &[&IdedExpr], works: Works) -> bool {
        let samples = every_sample();
        let places: Vec<Place> = operands.iter().map(|part| self.place(part)).collect();
        let read: usize = operands.iter().map(|part| read_by(part, self.ctx)).sum();
        let filled = (0..samples.len()).map(|i| self.filled(&samples, i));
        let mut scopes = std::iter::once(self.ctx.new_inner_scope()).chain(filled);
        scopes.any(|scope| {
            if !self.effort.pays(read) {
                return true;
            }
            let value = |part: &&IdedExpr| Value::resolve(part, &scope).unwrap_or(Value::Null);
            let values: Vec<Value> = operands.iter().map(value).collect();
            samples.iter().any(|sample| {
                let given = values.iter().zip(&places);
                let given: Vec<Value> = given.map(|(v, place)| place.value(v, sample)).collect();
                !self.effort.pays(given.iter().map(size).sum())
                    || self.works_with(node, given, works)
            })
        })
    }

    fn place(&self, part: &IdedExpr) -> Place {
        match Value::resolve(part, self.ctx) {
            // A part that fails was read before, and has no error of its own. Reading it again at each step would never end.
            Ok(value) if !self.reads_empty(part) || self.own(part, gives).is_some() => {
                Place::Fixed(value)
            }
            _ if self.is_picked(part) => Place::Anything,
            _ => Place::SameType,
        }
    }

    /// Does an empty field pick which value the part has, so that its type now says nothing?
    fn is_picked(&self, part: &IdedExpr) -> bool {
        let by_empty = picker(part).is_some_and(|p| self.reads_empty(p));
        by_empty || children(part).into_iter().any(|c| self.is_picked(c))
    }

    /// The scope with a value in every empty field: the sample at `i`, or one of its own kind.
    fn filled(&self, samples: &[Value], i: usize) -> Context<'_, '_> {
        let mut scope = self.ctx.new_inner_scope();
        for (name, kind) in self.empty {
            let known = kind.samples();
            let value = match known.iter().cycle().nth(i) {
                Some(sample) => convert::to_cel(sample),
                None => samples[i].clone(),
            };
            scope.add_variable_from_value(name.to_string(), value);
        }
        scope
    }

    /// Does the call or list work with these values as its operands?
    fn works_with(&self, node: &IdedExpr, values: Vec<Value>, works: Works) -> bool {
        let mut scope = self.ctx.new_inner_scope();
        let given = values.into_iter().enumerate().map(|(i, value)| {
            // No field has a space in its name, so this hides none.
            let name = format!("operand {i}");
            scope.add_variable_from_value(name.clone(), value);
            named(Expr::Ident(name))
        });
        let tried = replace_children(node, given.collect());
        works(&tried, &scope).is_ok()
    }

    /// Can the part have another value than now: with a value in the empty fields, or at another time?
    fn can_change(&self, part: &IdedExpr) -> bool {
        self.reads_empty(part) || self.is_timed(part)
    }

    /// Does the part ask for the time while that is made up? It is with samples in the fields; for an item it is the real one.
    fn is_timed(&self, part: &IdedExpr) -> bool {
        self.sampled && asks_for_the_time(part)
    }

    fn reads_empty(&self, part: &IdedExpr) -> bool {
        let read = part.references();
        self.empty.iter().any(|(name, _)| read.has_variable(name))
    }
}

/// The samples of every kind, an empty list, and one with members.
pub(super) fn every_sample() -> Vec<Value> {
    Kind::Json.samples().iter().map(convert::to_cel).collect()
}
