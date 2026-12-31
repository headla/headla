//! Expressions (issue #95): the formulas of calculated fields and the conditions of form rules, written in CEL (the Common
//! Expression Language, `cel` crate) with the functions of the registry in `functions/`. The same code runs on the server, which
//! decides, and in the admin, which previews. An expression is sandboxed: it can read the fields of one item and call the
//! registered functions, nothing else; it is limited in size and nesting and has no loops, so its cost grows with its length.
//!
//! Every number is a double (`7 / 2` is `3.5`); a field that is empty makes a formula that needs it empty, never an error.
//! An error with another cause is reported, whichever fields are empty (`cause`).

pub mod args;
mod cause;
mod choice;
mod convert;
mod effort;
mod fault;
pub mod functions;
mod lex;
mod over_limit;
mod parts;
mod place;
mod text_limit;
mod tried;
mod untaken;
mod ways;

use crate::items::{told, told_each};
use cel::{Context, IdedExpr, Program};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub use functions::{ExprFunction, Moment};
pub use lex::{MAX_DEPTH, MAX_ITEMS, MAX_RESULT_BYTES, MAX_SOURCE};
pub use text_limit::MAX_READ_BYTES;

/// Why a formula is refused or cannot be worked out: a sentence for the person who writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprError(String);

impl ExprError {
    pub(crate) fn new(m: impl Into<String>) -> Self {
        ExprError(m.into())
    }

    /// The sentence.
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ExprError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExprError {}

/// What a field holds, as far as a formula is concerned: used to try a formula out before it is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Text,
    Bool,
    /// A date or a time, written as text (`2026-11-26`).
    Date,
    /// Any JSON value: tried with every kind of value there is, and with lists.
    Json,
    /// Anything, and nothing says what: there is no sample.
    Any,
}

impl Kind {
    /// The kind of a value a formula gave; None for an empty one.
    pub fn of(v: &Value) -> Option<Kind> {
        match v {
            Value::Number(_) => Some(Kind::Number),
            Value::String(_) => Some(Kind::Text),
            Value::Bool(_) => Some(Kind::Bool),
            _ => None,
        }
    }

    /// The kind as a word for people.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Number => "a number",
            Kind::Text => "text",
            Kind::Bool => "a yes or no",
            Kind::Date => "a date",
            Kind::Json | Kind::Any => "any value",
        }
    }

    /// Values a field of this kind can hold, the most usual one first; none when nothing says what it holds.
    fn samples(self) -> Vec<Value> {
        match self {
            Kind::Number => [1.0, 0.0, -1.0, 0.5, 2026.0].map(Value::from).to_vec(),
            Kind::Text => ["a", "1"].map(Value::from).to_vec(),
            Kind::Bool => [true, false].map(Value::from).to_vec(),
            Kind::Date => ["2026-01-01", "2026-01-01T09:30:00+00:00"]
                .map(Value::from)
                .to_vec(),
            Kind::Json => {
                let single = [Kind::Number, Kind::Text, Kind::Bool, Kind::Date];
                let lists = [json!([]), json!([1, 2])];
                let single = single.into_iter().flat_map(Kind::samples);
                single.chain(lists).collect()
            }
            Kind::Any => vec![],
        }
    }
}

/// A formula that has been read: it can name its fields, be tried out and be worked out for an item. Only [`Expression::parse`] makes
/// one, so it has no `Default`.
pub struct Expression {
    formula: IdedExpr,
    fields: Vec<String>,
    /// How often the formula names each field.
    mentions: BTreeMap<String, usize>,
}

impl std::fmt::Debug for Expression {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Expression")
            .field("fields", &self.fields)
            .finish()
    }
}

impl Expression {
    /// Read a formula; refuses one that is empty, too long, too deep, has a loop or does not parse.
    pub fn parse(source: &str) -> Result<Expression, ExprError> {
        let text = lex::rewrite(source)?;
        let program = Program::compile(&text).map_err(|e| {
            // The error quotes the text, so it is taken from the one that is closest to what the person wrote.
            let written = lex::as_written(source).unwrap_or_default();
            ExprError::new(match Program::compile(&written) {
                Err(own) => fault::sentence(&written, &own),
                Ok(_) => fault::sentence(&text, &e),
            })
        })?;
        let refs = program.references();
        let mut fields: Vec<String> = refs.variables().into_iter().map(str::to_string).collect();
        fields.sort();
        let (mut formula, mut mentions) = (program.expression().clone(), BTreeMap::new());
        text_limit::prepare(&mut formula, &mut mentions);
        Ok(Expression {
            formula,
            fields,
            mentions,
        })
    }

    /// The fields the formula reads, by name.
    pub fn fields(&self) -> &[String] {
        &self.fields
    }

    /// Try the formula against the fields of a collection: it may read only those, and with a sample value of each kind it must
    /// work (a text added to a number is refused here, not when an item is saved). A json field is tried with each value it can
    /// hold, and one that works is enough. A branch of a choice that no sample takes must work with some value of its fields. The answer is
    /// the kinds of value the formula can give, at least one; None is a kind the samples could not tell.
    pub fn check(&self, known: &BTreeMap<String, Kind>) -> Result<Vec<Option<Kind>>, ExprError> {
        let kinds = self.check_taken(known)?;
        untaken::check(&self.formula, known).map(|()| kinds)
    }

    /// [`Expression::check`] without the branches that no sample takes: for a formula that was saved before they were tried
    /// (issue #1832).
    pub fn check_taken(
        &self,
        known: &BTreeMap<String, Kind>,
    ) -> Result<Vec<Option<Kind>>, ExprError> {
        self.reads_only(known)?;
        tried::kinds_given(&self.formula, known)
    }

    /// Refuse a formula that reads a name which is not `known`.
    fn reads_only(&self, known: &BTreeMap<String, Kind>) -> Result<(), ExprError> {
        if let Some(name) = self.fields.iter().find(|f| !known.contains_key(*f)) {
            let list: Vec<String> = known.keys().cloned().collect();
            return Err(ExprError::new(format!(
                "The formula reads \"{name}\", which is not a field. The fields are: {}.",
                told_each(&list),
                name = told(name)
            )));
        }
        Ok(())
    }

    /// The value for an item, as JSON. A field the formula needs that is empty or missing makes the answer empty (null); an error
    /// that no empty field caused is reported, and so is every limit on text (`over_limit`). An item whose fields hold too much text for
    /// the formula is refused before it runs, and so is a step that would build too much (`text_limit`). `kind_of` names the kind of value a field holds, to try a value in an empty one.
    pub fn eval(
        &self,
        item: &Map<String, Value>,
        now: i64,
        kind_of: impl Fn(&str) -> Kind,
    ) -> Result<Value, ExprError> {
        text_limit::input(&self.mentions, item)?;
        let ctx = context(&self.fields, item, now)?;
        let worked_out = outcome(&self.formula, &ctx);
        if worked_out.is_ok() {
            return worked_out;
        }
        over_limit::check(&self.formula, &ctx)?;
        let is_empty = |f: &&str| item.get(*f).is_none_or(Value::is_null);
        let fields = self.fields.iter().map(String::as_str);
        let empty: Vec<(&str, Kind)> = fields.filter(is_empty).map(|f| (f, kind_of(f))).collect();
        cause::own_error(&self.formula, &ctx, &empty).map_or(Ok(Value::Null), Err)
    }
}

/// What a formula can read and call: the `fields` of the item and the functions of the registry.
fn context(
    fields: &[String],
    item: &Map<String, Value>,
    now: i64,
) -> Result<Context<'static, 'static>, ExprError> {
    let mut ctx = Context::default();
    for f in fields {
        let v = item.get(f).map_or(cel::Value::Null, convert::to_cel);
        ctx.add_variable_from_value(f.clone(), v);
    }
    for entry in functions::shared().all() {
        let call = move |cel::extractors::Arguments(a): cel::extractors::Arguments| -> Result<cel::Value, cel::ExecutionError> {
            let json: Vec<Value> = a.iter().map(convert::from_cel).collect::<Result<_, _>>().map_err(|e| cel::ExecutionError::function_error(entry.id(), e))?;
            let out = entry.call(&json, Moment { now }).map_err(|e| cel::ExecutionError::function_error(entry.id(), e))?;
            Ok(convert::to_cel(&out))
        };
        ctx.add_function(&lex::callable(entry.id()), call)
            .map_err(|e| {
                ExprError::new(format!("The function {} cannot be added: {e}", entry.id()))
            })?;
    }
    ctx.add_function(text_limit::JOIN, text_limit::join)
        .map_err(|e| ExprError::new(format!("The operator + cannot be added: {e}")))?;
    Ok(ctx)
}

/// The answer of a formula, or of a part of one: an error of the engine and an answer Headla refuses are the same to the caller.
fn outcome(formula: &IdedExpr, ctx: &Context) -> Result<Value, ExprError> {
    let given = cel::Value::resolve(formula, ctx).map_err(|e| ExprError::new(failed(&e)))?;
    answer(&given)
}

/// The sentence for an error of the engine. The refusal of too much text is the same wherever it comes from. The engine repeats names, keys
/// and values of the formula in full, so its sentence is cut, unless it is one of a function or names only the kinds of the values.
fn failed(e: &cel::ExecutionError) -> String {
    match e {
        cel::ExecutionError::FunctionError { message, .. }
            if *message == text_limit::sentence() =>
        {
            message.clone()
        }
        cel::ExecutionError::FunctionError { .. } | cel::ExecutionError::NoSuchOverload(_) => {
            format!("The formula cannot be worked out: {e}")
        }
        _ => format!("The formula cannot be worked out: {}", told(&e.to_string())),
    }
}

/// The result of the engine as JSON, refused when it is too large.
fn answer(out: &cel::Value) -> Result<Value, ExprError> {
    let value = convert::from_cel(out).map_err(ExprError::new)?;
    answer_fits(&value).map(|()| value)
}

/// Refuse an answer that is too large.
fn answer_fits(value: &Value) -> Result<(), ExprError> {
    let fits = match value {
        Value::String(s) => s.len() <= MAX_RESULT_BYTES,
        Value::Array(_) => text_limit::fits(value),
        _ => true,
    };
    if !fits {
        return Err(ExprError::new(format!(
            "The formula gives more than {MAX_RESULT_BYTES} bytes."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod cause_tests;
#[cfg(test)]
mod choice_tests;
#[cfg(test)]
mod expr_tests;
#[cfg(test)]
mod fault_tests;
#[cfg(test)]
mod lex_tests;
#[cfg(test)]
mod tried_tests;
#[cfg(test)]
mod untaken_tests;
#[cfg(test)]
mod value_tests;
