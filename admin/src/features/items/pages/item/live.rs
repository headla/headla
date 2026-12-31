//! The item form while it is typed in (issue #95): the formulas and rules of the collection worked out from the text in the form, with
//! the same `evaluate` the server enforces with, so the form previews what a save will store. A calculated field shows its result at
//! once, a `show` rule hides a field, `required` and `readonly` rules mark one, and a `set` rule fills one in. The server decides on
//! save; this only shows.

use super::values::{to_text, value_of};
use crate::app::state::{core_field, CollectionInfo, FieldInfo};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::items::rules::evaluate;
use headla_core::Collection;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};

/// What the formulas and rules say about the form as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// Fields a `show` rule hides.
    pub hidden: BTreeSet<String>,
    /// Fields a `required` rule makes required.
    pub required: BTreeSet<String>,
    /// Fields a `readonly` rule locks.
    pub readonly: BTreeSet<String>,
    /// The text of every field a formula works out: the form holds it, and the saved item holds it too.
    pub calculated: HashMap<String, String>,
    /// The text of every field a `set` rule fills in now.
    pub set: HashMap<String, String>,
}

/// The data model the core evaluates: the fields with their types, formulas and rules.
fn model(info: &CollectionInfo) -> Collection {
    let fields = info
        .fields
        .iter()
        .filter_map(|f| {
            // A kind this admin does not know has no value a formula could read.
            let mut field = core_field(&f.field, &f.kind, f.related.as_deref())?;
            field.label = Some(f.title());
            field.formula = f.formula.clone();
            field.rules = f.rules.clone();
            Some(field)
        })
        .collect();
    Collection {
        collection: info.name.clone(),
        fields,
        ..Collection::default()
    }
}

/// The fields of the form as values; a text that is not a value yet (half a number) is left out, as an empty field.
fn given(info: &CollectionInfo, form: &HashMap<String, String>) -> Map<String, Value> {
    let read = |f: &FieldInfo| {
        let text = form.get(&f.field).cloned().unwrap_or_default();
        value_of(f, text).ok().map(|v| (f.field.clone(), v))
    };
    info.fields
        .iter()
        .filter(|f| !f.holds_many())
        .filter_map(read)
        .collect()
}

/// Work the formulas and rules out for the form text at `now` (seconds since 1970). A lock is judged as the server judges it, on the
/// item as stored (`stored`, none for a new item, which has nothing to protect), not on what is being typed.
pub fn of(
    info: &CollectionInfo,
    form: &HashMap<String, String>,
    stored: Option<&Map<String, Value>>,
    now: i64,
) -> Live {
    if info
        .fields
        .iter()
        .all(|f| f.formula.is_none() && f.rules.is_empty())
    {
        return Live::default();
    }
    let model = model(info);
    let done = evaluate(&model, &given(info, form), now);
    let readonly = stored.map(|s| evaluate(&model, s, now).readonly);
    let text = |f: &FieldInfo| done.values.get(&f.field).map(|v| to_text(f, v));
    let mut live = Live {
        hidden: done.hidden,
        required: done.required,
        readonly: readonly.unwrap_or_default(),
        ..Live::default()
    };
    for f in &info.fields {
        let into = if f.formula.is_some() {
            Some(&mut live.calculated)
        } else if done.set.contains(&f.field) {
            Some(&mut live.set)
        } else {
            None
        };
        if let (Some(into), Some(text)) = (into, text(f)) {
            into.insert(f.field.clone(), text);
        }
    }
    live
}

/// Seconds since 1970 in the browser, the moment `now()` of a formula gives.
fn now() -> i64 {
    (crate::platform::time::now_ms() / 1000.0) as i64
}

/// Keep the form's text for calculated fields and `set` rules in step with what they work out now: a result is not something a person
/// typed, so it goes into the saved text too (the page is not "changed" because a sum moved), and a value a `set` rule gives is a change.
pub fn use_sync(info: CollectionInfo, ed: super::Editing) {
    use_effect(move || {
        let live = of(
            &info,
            &ed.form.read(),
            ed.loaded.read().as_ref().map(|i| &i.0),
            now(),
        );
        let (mut form, mut initial) = (ed.form, ed.initial);
        for (name, text) in &live.calculated {
            if form.peek().get(name) != Some(text) {
                form.write().insert(name.clone(), text.clone());
                initial.write().insert(name.clone(), text.clone());
            }
        }
        for (name, text) in &live.set {
            if form.peek().get(name) != Some(text) {
                form.write().insert(name.clone(), text.clone());
            }
        }
    });
}

/// The live state of the form as it is now, for drawing it.
pub fn current(info: &CollectionInfo, ed: super::Editing) -> Live {
    of(
        info,
        &ed.form.read(),
        ed.loaded.read().as_ref().map(|i| &i.0),
        now(),
    )
}

/// The formula written with the labels of the fields it reads (`A + B`), not their keys; the texts in quotes stay as they are.
pub fn readable(formula: &str, info: &CollectionInfo) -> String {
    let (mut out, mut word, mut quote) = (String::new(), String::new(), None::<char>);
    let flush = |word: &mut String, out: &mut String| {
        match info.fields.iter().find(|f| f.field == *word) {
            Some(f) => out.push_str(&f.title()),
            None => out.push_str(word),
        }
        word.clear();
    };
    let mut chars = formula.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                out.push(c);
                // A backslash keeps the next character in the text, as the formula reader does (`'it\'s'`).
                if c == '\\' {
                    out.extend(chars.next());
                } else {
                    quote = (c != q).then_some(q);
                }
            }
            None if c.is_alphanumeric() || c == '_' => word.push(c),
            None => {
                flush(&mut word, &mut out);
                out.push(c);
                quote = (c == '\'' || c == '"').then_some(c);
            }
        }
    }
    flush(&mut word, &mut out);
    out
}

/// The field as the form draws it now: a calculated field is a result with its formula as help text, a locked field says so, a field
/// a rule requires is marked as required.
pub fn adjust(f: FieldInfo, live: &Live, info: &CollectionInfo) -> FieldInfo {
    let mut f = f;
    if let Some(formula) = f.formula.clone() {
        f.readonly = true;
        if f.help_text.trim().is_empty() {
            f.help_text = t!(
                "items-item-calculated",
                formula = isolate(&readable(&formula, info))
            );
        }
    } else if live.readonly.contains(&f.field) && !f.readonly && f.rights.editable(false) {
        // A lock that stays keeps its own reason: the project's, or the role's (a rule locks saved items only, so the right to change one
        // counts). Only a lock the rule adds is "locked right now" (issue #1324).
        f.locked_by_rule = true;
        f.readonly = true;
        if f.help_text.trim().is_empty() {
            f.help_text = t!("items-item-locked-now");
        }
    }
    f.required = f.required || live.required.contains(&f.field);
    f
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
