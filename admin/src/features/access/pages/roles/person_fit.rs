//! Which fields a rule may compare with the signed-in person (issue #1343). The server refuses `auth.uid` on a number, a date, a yes/no
//! and a link to items with number keys when a rule is saved, so the value box offers "the signed-in person" only where the column
//! takes the id of a person: text, a UUID, or a link to items with UUID or text keys. Pure logic, so it is unit-tested.

use super::owner::{owner_choices, through, words_of};
use super::rule::{Op, Val};
use super::scope::Scope;
use crate::app::state::FieldInfo;
use crate::i18n::{isolate, t};
use headla_core::model::id_types::{self, KeyKind};

/// Can a field take the id of the signed-in person?
#[derive(Clone, PartialEq, Debug)]
pub enum Fit {
    Holds,
    Cannot,
    /// Only the condition "contains" takes a person (a JSON list of ids).
    ContainsOnly,
    /// It cannot, but the field behind it can: the words of that field ("Author's User") and its path (`author.user_id`).
    Use(String, String),
}

/// What the schema says about a collection: the ID type of its items and its fields; None when it is not known.
pub type Related<'a> = &'a dyn Fn(&str) -> Option<(String, Vec<FieldInfo>)>;

/// The answer for one field; None when the schema does not tell (a link to a collection it does not know).
fn fit_field(f: &FieldInfo, related: Related) -> Option<Fit> {
    if f.points_at_one() {
        let target = f.related.as_deref()?;
        if target == "users" {
            return Some(Fit::Holds);
        }
        // The kind of key the server names for the link; else the one of the collection, when the schema knows it.
        let kind = match f.related_key {
            Some(kind) => kind,
            None => id_types::of(&related(target)?.0).key_kind(),
        };
        if kind != KeyKind::default() {
            return Some(Fit::Holds);
        }
        let behind = |name: &str| fields_of(name, related);
        let choices = owner_choices(std::slice::from_ref(f), &behind);
        return Some(
            choices
                .into_iter()
                .next()
                .map_or(Fit::Cannot, |c| Fit::Use(c.label, c.path)),
        );
    }
    Some(match f.kind.as_str() {
        "string" | "text" | "uuid" => Fit::Holds,
        "json" => Fit::ContainsOnly,
        _ => Fit::Cannot,
    })
}

fn fields_of(name: &str, related: Related) -> Vec<FieldInfo> {
    related(name).map(|(_, fields)| fields).unwrap_or_default()
}

/// The answer for a field of the collection, or a path through links (`author.user_id`, judged by its last field).
pub fn fit_of(path: &str, fields: &[FieldInfo], related: Related) -> Option<Fit> {
    let mut known = fields.to_vec();
    let mut keys = path.split('.').peekable();
    let mut before = String::new();
    let mut said: Option<String> = None;
    while let Some(key) = keys.next() {
        let f = known.iter().find(|f| f.field == key)?.clone();
        if keys.peek().is_none() {
            // The field to use behind the last link is named by its whole path, the steps before it kept.
            return Some(match fit_field(&f, related)? {
                Fit::Use(words, behind) => Fit::Use(
                    said.map_or(words.clone(), |s| through(&s, &words)),
                    format!("{before}{behind}"),
                ),
                other => other,
            });
        }
        let step = words_of(&f);
        said = Some(said.map_or(step.clone(), |s| through(&s, &step)));
        before.push_str(key);
        before.push('.');
        known = fields_of(f.related.as_deref()?, related);
    }
    None
}

/// The words beside a row that compares `label` with the person, when it cannot be.
pub fn note(label: &str, fit: &Fit) -> Option<String> {
    match fit {
        Fit::Holds => None,
        Fit::Cannot => Some(t!("access-rule-cannot-hold", field = isolate(label))),
        Fit::ContainsOnly => Some(t!(
            "access-rule-cannot-hold-contains",
            field = isolate(label),
            condition = Op::Contains.label()
        )),
        Fit::Use(words, _) => Some(t!(
            "access-rule-cannot-hold-use",
            field = isolate(label),
            behind = isolate(words)
        )),
    }
}

/// The fields among `paths` that cannot hold a person, each with the words that say so (`label` names a field).
pub fn unfit(
    fields: &[FieldInfo],
    related: Related,
    paths: &[String],
    label: &dyn Fn(&str) -> String,
) -> Vec<(String, String)> {
    paths
        .iter()
        .filter_map(|p| {
            let words = note(&label(p), &fit_of(p, fields, related)?)?;
            Some((p.clone(), words))
        })
        .collect()
}

/// The fields to add to the field picker of a row: for each link among `paths` that cannot hold a person but has a field behind it
/// that can, that field's path and words ("author.user_id", "Author's User"), once each.
pub fn reach(fields: &[FieldInfo], related: Related, paths: &[String]) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = vec![];
    for p in paths {
        if let Some(Fit::Use(words, path)) = fit_of(p, fields, related) {
            if !all.iter().any(|(k, _)| *k == path) {
                all.push((path, words));
            }
        }
    }
    all
}

/// The paths among `paths` that take a person with the condition "contains" only.
pub fn contains_only(fields: &[FieldInfo], related: Related, paths: &[String]) -> Vec<String> {
    let only = |p: &&String| fit_of(p, fields, related) == Some(Fit::ContainsOnly);
    paths.iter().filter(only).cloned().collect()
}

/// The words that say `field` cannot be compared with the signed-in person with condition `op`; None when it can. `unfit` lists the
/// fields that take no person, `contains_only` those of them that take one with "contains".
pub fn blocked<'a>(
    unfit: &'a [(String, String)],
    contains_only: &[String],
    field: &str,
    op: Op,
) -> Option<&'a str> {
    if op == Op::Contains && contains_only.iter().any(|k| k == field) {
        return None;
    }
    unfit
        .iter()
        .find(|(k, _)| k == field)
        .map(|(_, words)| words.as_str())
}

/// The fields a scope compares with the signed-in person: the owner field, and each row that holds "the signed-in person" and asks
/// for a value (a row "is empty" keeps a person it no longer uses, and the server takes it), each with its condition.
pub fn compared(scope: &Scope) -> Vec<(String, Op)> {
    match scope {
        Scope::Own(field) if !field.trim().is_empty() => vec![(field.trim().to_string(), Op::Is)],
        Scope::Rule(rows) => rows
            .iter()
            .filter(|r| r.value == Val::Me && r.op.needs_value())
            .map(|r| (r.field.clone(), r.op))
            .collect(),
        _ => vec![],
    }
}

#[cfg(test)]
#[path = "person_fit_tests.rs"]
mod tests;
