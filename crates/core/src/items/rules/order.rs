//! The order in which the fields of an item get their worked out values: each field after the fields that its formula and its value
//! rules (`set`) read, so a rule sees what the formulas gave and a formula sees what a rule gave.

use super::actions::Phase;
use super::evaluate::rules_of;
use crate::items::expr::Expression;
use crate::model::{Collection, Field};
use std::collections::{BTreeMap, BTreeSet};

/// A field whose value is worked out: by its formula, by its value rules, or by the formula and then the rules.
pub(super) struct Step<'a> {
    pub field: &'a Field,
    /// Its formula, when it has one that can be read.
    pub formula: Option<Expression>,
    /// The fields its value rules read, without itself (a rule may ask what its own field holds).
    rules_read: Vec<String>,
}

impl Step<'_> {
    fn name(&self) -> &str {
        &self.field.field
    }

    fn formula_reads(&self) -> &[String] {
        self.formula.as_ref().map_or(&[], |e| e.fields())
    }
}

/// The steps of a collection in the order of its fields.
fn steps(c: &Collection) -> Vec<Step<'_>> {
    let step = |field| {
        let rules: Vec<_> = rules_of(field, Phase::Before).collect();
        let formula = field.formula.as_deref().filter(|_| field.is_calculated());
        let formula = formula.and_then(|src| Expression::parse(src).ok());
        if rules.is_empty() && formula.is_none() {
            return None;
        }
        let sources = rules
            .iter()
            .flat_map(|(rule, _)| [Some(&rule.when), rule.value.as_ref()])
            .flatten();
        let mut rules_read: Vec<String> = sources
            .filter_map(|src| Expression::parse(src).ok())
            .flat_map(|e| e.fields().to_vec())
            .collect();
        rules_read.retain(|name| *name != field.field);
        Some(Step {
            field,
            formula,
            rules_read,
        })
    };
    c.fields.iter().filter_map(step).collect()
}

/// For each step, the steps it waits for: those it reads, those they read, and so on. A step in a circle waits for itself.
fn waits(steps: &[Step]) -> BTreeMap<String, BTreeSet<String>> {
    let reads: BTreeMap<&str, Vec<&String>> = steps
        .iter()
        .map(|s| {
            (
                s.name(),
                s.formula_reads().iter().chain(&s.rules_read).collect(),
            )
        })
        .collect();
    let all_of = |name: &str| {
        let mut seen = BTreeSet::new();
        let mut next = reads[name].clone();
        while let Some(read) = next.pop() {
            if let Some(more) = reads.get(read.as_str()) {
                if seen.insert(read.clone()) {
                    next.extend(more);
                }
            }
        }
        seen
    };
    steps
        .iter()
        .map(|s| (s.name().to_string(), all_of(s.name())))
        .collect()
}

/// The steps in the order of the work. In a circle the first field whose formula can be worked out goes first: fields may fill each other
/// in through their rules alone, and a model saved before issue #1239 may hold a circle through a rule and a formula. Formulas that
/// read each other in a circle, which no model can be saved with, are left out.
pub(super) fn work_order(c: &Collection) -> Vec<Step<'_>> {
    let mut todo = steps(c);
    let waits = waits(&todo);
    let mut done = vec![];
    while let Some(at) = todo.iter().position(|s| {
        let open = |name: &String| todo.iter().any(|o| o.name() == name);
        let in_a_circle_with = |name: &String| waits[name].contains(s.name());
        !s.formula_reads().iter().any(open)
            && waits[s.name()]
                .iter()
                .filter(|name| open(name))
                .all(in_a_circle_with)
    }) {
        done.push(todo.remove(at));
    }
    done
}

/// The fields that wait for themselves through a formula, in the order of the collection.
pub(super) fn circle(c: &Collection) -> Vec<&Field> {
    let steps = steps(c);
    let waits = waits(&steps);
    let through_a_formula = |s: &&Step| {
        steps.iter().any(|f| {
            f.formula.is_some()
                && waits[s.name()].contains(f.name())
                && waits[f.name()].contains(s.name())
        })
    };
    steps
        .iter()
        .filter(through_a_formula)
        .map(|s| s.field)
        .collect()
}
