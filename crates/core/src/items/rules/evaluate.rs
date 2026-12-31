//! Working out a form: the values an item will have (formulas and `set` rules applied) and what its rules say about each field.

use super::actions::{self, Phase, RuleAction, Truth};
use super::check::{kind_of, rule_reads};
use super::order::{work_order, Step};
use super::Rule;
use crate::items::expr::{ExprError, Expression, Kind};
use crate::model::types::FilterClass;
use crate::model::{Collection, Field};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// The state of an item form after its formulas and rules.
#[derive(Clone, Debug, Default)]
pub struct Form {
    /// The values of the item: what was given, with `set` rules and formulas applied.
    pub values: Map<String, Value>,
    /// Fields a `show` rule hides.
    pub hidden: BTreeSet<String>,
    /// Fields a `required` rule makes required now.
    pub required: BTreeSet<String>,
    /// Fields a `readonly` rule locks now.
    pub readonly: BTreeSet<String>,
    /// Fields a `set` rule gave a value now.
    pub set: BTreeSet<String>,
    /// Fields whose `valid` rule fails, with the message.
    pub invalid: Vec<(String, String)>,
    /// Formulas and conditions that could not be worked out, by field.
    pub problems: Vec<(String, ExprError)>,
}

fn truth_of(v: &Value) -> Truth {
    match v {
        Value::Bool(true) => Truth::Yes,
        Value::Bool(false) => Truth::No,
        _ => Truth::Unknown,
    }
}

/// The value of one expression of the collection, for an item with these values.
fn value_of(
    c: &Collection,
    e: &Expression,
    values: &Map<String, Value>,
    now: i64,
) -> Result<Value, ExprError> {
    e.eval(values, now, |name| c.field(name).map_or(Kind::Any, kind_of))
}

/// [`value_of`] for an expression as it is written.
fn work_out(
    c: &Collection,
    src: &str,
    values: &Map<String, Value>,
    now: i64,
) -> Result<Value, ExprError> {
    value_of(c, &Expression::parse(src)?, values, now)
}

/// The rules of one phase on a field, with their actions. A rule that would give a value to a field that takes none (a link, issue
/// #1229) is passed over.
pub(super) fn rules_of(
    f: &Field,
    phase: Phase,
) -> impl Iterator<Item = (&Rule, &'static dyn RuleAction)> {
    f.rules.iter().filter_map(move |rule| {
        let action = actions::shared().get(&rule.action)?;
        let runs = action.phase() == phase;
        let takes = !action.needs_value() || f.takes_worked_out_value();
        (runs && takes).then_some((rule, action))
    })
}

/// Run one rule of a field over the form. Its value is worked out only while its condition holds: `a / b` when `b != 0` is no problem for
/// a `b` of 0.
fn run_rule(
    c: &Collection,
    f: &Field,
    (rule, action): (&Rule, &dyn RuleAction),
    now: i64,
    form: &mut Form,
) {
    let worked_out = work_out(c, &rule.when, &form.values, now).and_then(|when| {
        let truth = truth_of(&when);
        let value = match &rule.value {
            Some(src) if truth == Truth::Yes && action.needs_value() => {
                Some(work_out(c, src, &form.values, now)?)
            }
            _ => None,
        };
        Ok((truth, value))
    });
    match worked_out {
        Ok((truth, value)) => action.apply(f, rule, truth, value, form),
        Err(e) => form.problems.push((f.field.clone(), e)),
    }
}

/// Give a field its value: its formula, and then its value rules. A rule that applies replaces the result of the formula, also when the
/// formula failed. Until one does, a rule that reads the field itself is passed over: there is no result to read, only the value from before.
fn give_value(c: &Collection, step: Step, now: i64, form: &mut Form) {
    let field = step.field;
    let mut failed = None;
    match step.formula.map(|e| value_of(c, &e, &form.values, now)) {
        Some(Ok(v)) => {
            form.values.insert(field.field.clone(), fitted(field, v));
        }
        Some(Err(e)) => failed = Some(e),
        None => {}
    }
    for (rule, action) in rules_of(field, Phase::Before) {
        if failed.is_some() && rule_reads(rule, &[&field.field]) {
            continue;
        }
        run_rule(c, field, (rule, action), now, form);
        if form.set.contains(&field.field) {
            failed = None;
        }
    }
    form.problems
        .extend(failed.map(|e| (field.field.clone(), e)));
}

/// The values with a number that arrives as text (a decimal or float is answered as text, so no digit is lost) read as a number,
/// so a formula adds `"1"` and `"4"` and gets 5, not "14".
fn numbers_read(c: &Collection, given: &Map<String, Value>) -> Map<String, Value> {
    let mut values = given.clone();
    for f in c
        .fields
        .iter()
        .filter(|f| f.field_type.filter_class() == FilterClass::Number)
    {
        let read = values
            .get(&f.field)
            .and_then(Value::as_str)
            .and_then(|s| s.trim().parse::<f64>().ok());
        if let Some(n) = read.and_then(serde_json::Number::from_f64) {
            values.insert(f.field.clone(), Value::Number(n));
        }
    }
    values
}

/// The value of a formula or a `set` rule as its field holds it: a whole-number field gets the nearest whole number (halves away from zero), so
/// `a / 2` never gives a value the field would refuse. A result that does not fit 64 bits stays as it is, and the field refuses it.
pub(super) fn fitted(f: &Field, v: Value) -> Value {
    let whole = f.field_type == crate::model::types::integer::TYPE;
    let range = i64::MIN as f64..-(i64::MIN as f64);
    match v.as_f64().map(f64::round) {
        // The cast is exact: the number is whole and in the range.
        Some(n) if whole && range.contains(&n) => Value::from(n as i64),
        _ => v,
    }
}

/// The form of an item whose fields have `given` values, at `now` (seconds since 1970): first each worked out value, after the values it
/// is worked out from, and then what the other rules say about the item as it will be.
pub fn evaluate(c: &Collection, given: &Map<String, Value>, now: i64) -> Form {
    let mut form = Form {
        values: numbers_read(c, given),
        ..Form::default()
    };
    for step in work_order(c) {
        give_value(c, step, now, &mut form);
    }
    for f in &c.fields {
        for rule in rules_of(f, Phase::After) {
            run_rule(c, f, rule, now, &mut form);
        }
    }
    form
}
