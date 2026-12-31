//! Trying a formula with samples of what its fields hold, before it is saved. A json field can hold any value, so it is tried with one of
//! each kind and with lists (issue #1336); every other field is tried with the most usual value of its kind.

use super::ways::ways;
use super::{cause, context, outcome, ExprError, Kind};
use cel::{Context, IdedExpr};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// What a json field is tried with: a value of each kind, and lists whose members are of each kind (issue #1828). The search for the
/// cause of an error (`cause`) does without the lists of texts, of yes and no and of dates: it runs at each write, has a limit, and
/// tries every sample with every other one.
fn json_samples() -> Vec<Value> {
    let lists = [
        json!(["a", "b"]),
        json!([true, false]),
        json!(["2026-01-01", "2026-01-02"]),
    ];
    let mut samples = Kind::Json.samples();
    samples.extend(lists);
    samples
}

/// The fields a formula reads, with the values it is tried with.
pub(super) struct Samples<'a> {
    /// Each field with the kind of value it holds.
    pub(super) fields: Vec<(&'a str, Kind)>,
    /// The usual value of each field; none in a json field and in a link.
    pub(super) usual: Context<'static, 'static>,
    /// The usual values with one sample in every json field: one scope for each sample, or the usual values alone without a json field.
    pub(super) scopes: Vec<Context<'static, 'static>>,
}

impl<'a> Samples<'a> {
    /// The samples for the fields that `formula` reads: a way through a formula reads fewer than the whole.
    pub(super) fn new(
        formula: &IdedExpr,
        known: &'a BTreeMap<String, Kind>,
    ) -> Result<Samples<'a>, ExprError> {
        let reads = formula.references();
        let read = known.iter().filter(|(f, _)| reads.has_variable(f));
        let fields: Vec<(&str, Kind)> = read.map(|(f, kind)| (f.as_str(), *kind)).collect();
        let names: Vec<String> = fields.iter().map(|(f, _)| f.to_string()).collect();
        let with = |json: &Value| {
            let value = |kind: Kind| match kind {
                Kind::Json => json.clone(),
                _ => kind.samples().into_iter().next().unwrap_or_default(),
            };
            let item = fields.iter().map(|(f, kind)| (f.to_string(), value(*kind)));
            context(&names, &item.collect::<Map<_, _>>(), 0)
        };
        let samples = match fields.iter().any(|(_, kind)| *kind == Kind::Json) {
            true => json_samples(),
            false => vec![Value::Null],
        };
        Ok(Samples {
            usual: with(&Value::Null)?,
            scopes: samples.iter().map(with).collect::<Result<_, _>>()?,
            fields,
        })
    }

    /// The kinds the formula gives with the samples that work, None for a kind they cannot tell; never an empty list. A sample that
    /// fails beside a link or with several json fields counts as None. An error when no sample works. All json fields get the same
    /// sample, so when none works the error counts only if no other values in them would help either, as when an item with empty json
    /// fields is written.
    fn kinds(&self, formula: &IdedExpr) -> Result<Vec<Option<Kind>>, ExprError> {
        let given = self
            .scopes
            .iter()
            .filter_map(|ctx| outcome(formula, ctx).ok());
        let mut gives: Vec<Option<Kind>> = given.map(|v| Kind::of(&v)).collect();
        // A link has no sample, and several json fields are never tried with values of two kinds. A sample can fail for that reason
        // alone, so the formula can give any kind with the right values.
        let untried = self.of_kind(Kind::Json).count() > 1 || self.links().next().is_some();
        if gives.len() < self.scopes.len() && untried {
            gives.push(None);
        }
        if !gives.is_empty() {
            return Ok(gives);
        }
        let empty: Vec<(&str, Kind)> = self.of_kind(Kind::Json).map(|f| (f, Kind::Json)).collect();
        cause::own_error(formula, &self.usual, &empty).map_or(Ok(vec![None]), Err)
    }

    /// The fields that can hold anything, for which there is no sample.
    pub(super) fn links(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.of_kind(Kind::Any)
    }

    fn of_kind(&self, wanted: Kind) -> impl Iterator<Item = &'a str> + '_ {
        let fields = self.fields.iter().filter(move |(_, kind)| *kind == wanted);
        fields.map(|(name, _)| *name)
    }
}

/// The kinds of value the formula can give, None for a kind that cannot be told; never an empty list. An error when no sample
/// works ([`Samples::kinds`]). A json field can pick a part that no sample takes (`flag == name ? 0 : 'x'`, where both fields
/// get the same sample), so the kinds of each way through the formula count as well. A way that never works adds nothing.
pub(super) fn kinds_given(
    formula: &IdedExpr,
    known: &BTreeMap<String, Kind>,
) -> Result<Vec<Option<Kind>>, ExprError> {
    let samples = Samples::new(formula, known)?;
    let mut gives = samples.kinds(formula)?;
    let json: Vec<&str> = samples.of_kind(Kind::Json).collect();
    let Some(ways) = ways(formula, &json) else {
        gives.push(None);
        return Ok(gives);
    };
    for way in ways {
        let kinds = Samples::new(&way, known).and_then(|samples| samples.kinds(&way));
        for kind in kinds.unwrap_or_default() {
            if !gives.contains(&kind) {
                gives.push(kind);
            }
        }
    }
    Ok(gives)
}
