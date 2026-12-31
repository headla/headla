//! What the side panel of a cell reads before it draws (issue #432, moved out of `AccessPanel`): the collection's name, its fields
//! with their words and fixed choices, the owners the picker offers, and the words the panel says (its title, the sentence at the
//! bottom, and whether Done waits for a rule to be finished).

use super::area;
use super::level::{CellDraft, Scope};
use super::owner::{offered_paths, owners_for, path_words, OwnerChoice};
use super::person_fit;
use super::preset::FillField;
use super::rule::{Cond, Op, Val};
use super::scope::{asks_items, asks_save};
use super::words;
use crate::app::state::{FieldInfo, Schema};
use crate::components::Opt;
use crate::i18n::{isolate, t};
use crate::presentation::shared::choice_opts;
use headla_core::access::resources;

/// What the questions of the panel read about the collection: its name, its fields with their words and fixed choices, the fields
/// that can hold a person (with a saved owner they do not offer) and what is still missing from a rule.
#[derive(Clone, PartialEq, Default)]
pub struct Facts {
    pub title: String,
    pub fields: Vec<String>,
    pub labels: Vec<(String, String)>,
    pub choices: Vec<(String, Vec<Opt>)>,
    pub owners: Vec<OwnerChoice>,
    pub hint: String,
    /// The fields a rule may not compare with the signed-in person, each with the words that say so (issue #1343).
    pub unfit: Vec<(String, String)>,
    /// The fields of `unfit` that take the signed-in person with the condition "contains" (a JSON list of ids).
    pub contains_only: Vec<String>,
    /// The fields behind a link that the field picker of a row adds, each with its path and words (`author.user_id`, "Author's User").
    pub reach: Vec<(String, String)>,
    /// The fields the "Fill in" block offers, with the variables each takes (none: the cell has no block).
    pub fill: Vec<FillField>,
    /// What stops Done while a rule compares such a field with the signed-in person; empty when nothing does.
    pub misfit: String,
}

/// The words the panel says: its title ("Editors: edit articles"), the sentence at the bottom, and whether Done waits.
pub struct Said {
    pub heading: String,
    pub summary: String,
    pub waiting: bool,
}

/// The halves of a draft a rule is judged on: only those the privilege asks, since an add has no `items` and a select or delete no `save`.
fn judged(d: &CellDraft) -> Vec<&Scope> {
    let mut halves = vec![];
    if asks_items(&d.privilege) {
        halves.push(&d.items);
    }
    if asks_save(&d.privilege) {
        halves.push(&d.save);
    }
    halves
}

/// The fields to judge: those of the collection, and the fields the rows of `halves` and the `compared` ones name.
fn paths_of(fields: &[String], halves: &[&Scope], compared: &[(String, Op)]) -> Vec<String> {
    let rows = halves.iter().filter_map(|s| match s {
        Scope::Rule(rows) => Some(rows),
        _ => None,
    });
    let named = rows
        .flatten()
        .map(|r: &Cond| &r.field)
        .chain(compared.iter().map(|(f, _)| f));
    let mut paths = fields.to_vec();
    for field in named {
        if !paths.contains(field) {
            paths.push(field.clone());
        }
    }
    paths
}

impl Facts {
    /// The facts of the collection of a draft and what the panel says about it to `who` (the people who hold the role). While the
    /// schema is loading the collection is named by its key and has no fields. A system area has the fields it declares (issue #1141).
    pub fn of(schema: &Schema, d: &CellDraft, who: &str) -> (Facts, Said) {
        let info = schema.collection(&d.collection);
        let fields = info.map(|c| c.fields.as_slice()).unwrap_or_default();
        let related = |name: &str| {
            schema
                .collection(name)
                .map(|c| c.fields.clone())
                .unwrap_or_default()
        };
        let (owners, owner_words) = owners_for(
            info.map(|c| c.fields.as_slice()),
            &related,
            &d.items,
            &d.save,
        );
        let system = resources::find(&d.collection);
        let labels: Vec<(String, String)> = match system {
            Some(_) => area::fields_of(&d.collection, &d.privilege),
            None => fields
                .iter()
                .map(|f| (f.field.clone(), f.title()))
                .collect(),
        };
        let mut facts = Facts {
            title: match (info, system) {
                (Some(c), _) => c.title(),
                (None, Some(area)) => area.label.to_string(),
                (None, None) => d.collection.clone(),
            },
            fields: labels.iter().map(|(key, _)| key.clone()).collect(),
            labels,
            choices: fields
                .iter()
                .filter(|f| !f.choices.is_empty())
                .map(|f| (f.field.clone(), choice_opts(f)))
                .collect(),
            owners,
            ..Facts::default()
        };
        facts.set_person_fit(schema, d);
        let things = isolate(&facts.title.to_lowercase());
        let verb = words::verb(&d.privilege);
        // What is missing from a rule is said beside the rule; the sentence at the bottom says the choice in words.
        let hint = words::unfinished(d, &|k: &str| facts.label_of(k));
        let waits = hint.is_some() || !facts.misfit.is_empty();
        let spoken = facts.spoken(d);
        let said = Said {
            heading: t!(
                "access-panel-title",
                role = who,
                verb = verb,
                things = things
            ),
            summary: words::summary(who, &things, &spoken, &owner_words),
            waiting: waits,
        };
        facts.hint = hint.unwrap_or_default();
        (facts, said)
    }

    /// Put the words of the fields and of their fixed values into a rule, for the sentence that says it.
    fn say_rule(&self, scope: &mut Scope) {
        let Scope::Rule(rows) = scope else { return };
        for row in rows {
            let choices = self.choices.iter().find(|(f, _)| *f == row.field);
            if let (Val::Text(value), Some((_, all))) = (&mut row.value, choices) {
                if let Some(choice) = all.iter().find(|c| c.value == *value) {
                    value.clone_from(&choice.label);
                }
            }
            row.field = self.label_of(&row.field);
        }
    }

    /// Which fields cannot take the signed-in person, and whether a rule of the draft compares one of them with the person.
    fn set_person_fit(&mut self, schema: &Schema, d: &CellDraft) {
        // A system area has no schema fields: the server judges its rules.
        let (None, Some(info)) = (
            resources::find(&d.collection),
            schema.collection(&d.collection),
        ) else {
            return;
        };
        let related = |name: &str| {
            schema
                .collection(name)
                .map(|c| (c.id_type.clone(), c.fields.clone()))
        };
        let halves = judged(d);
        let compared: Vec<(String, Op)> = halves
            .iter()
            .copied()
            .flat_map(person_fit::compared)
            .collect();
        let paths = paths_of(&self.fields, &halves, &compared);
        let in_words = |k: &str| self.words_of_path(k, schema, &info.fields);
        let unfit = person_fit::unfit(&info.fields, &related, &paths, &in_words);
        let mut reach = person_fit::reach(&info.fields, &related, &paths);
        // A path a row names keeps its words once picked, though no row names the link before it any more (issue #1495).
        for p in paths.iter().filter(|p| p.contains('.')) {
            if !reach.iter().any(|(k, _)| k == p) {
                reach.push((p.clone(), in_words(p)));
            }
        }
        self.reach = reach;
        let only = person_fit::contains_only(&info.fields, &related, &paths);
        self.misfit = compared
            .iter()
            .find_map(|(c, op)| person_fit::blocked(&unfit, &only, c, *op))
            .unwrap_or_default()
            .to_string();
        self.unfit = unfit;
        self.contains_only = only;
    }

    /// The words of a field or of a path through links: its label, else each step of the path in words, else its key.
    fn words_of_path(&self, key: &str, schema: &Schema, fields: &[FieldInfo]) -> String {
        let fields_of = |c: &str| {
            schema
                .collection(c)
                .map(|c| c.fields.clone())
                .unwrap_or_default()
        };
        match self.labels.iter().find(|(l, _)| l == key) {
            Some((_, label)) => label.clone(),
            None if key.contains('.') => path_words(key, fields, &fields_of).0,
            None => key.to_string(),
        }
    }

    /// The draft with its fields and the fixed values of its rules named by their words, as the boxes above the sentence name them.
    fn spoken(&self, d: &CellDraft) -> CellDraft {
        let mut spoken = d.clone();
        for field in spoken.fields.iter_mut().flatten() {
            *field = self.label_of(field);
        }
        for row in &mut spoken.presets {
            row.field = self.label_of(&row.field);
        }
        self.say_rule(&mut spoken.items);
        self.say_rule(&mut spoken.save);
        spoken
    }

    /// The fields and their words for the field picker of a rule row: the fields of the collection, then the fields behind its links.
    pub fn rule_choices(&self) -> (Vec<String>, Vec<(String, String)>) {
        let mut fields = self.fields.clone();
        let mut labels = self.labels.clone();
        for (path, words) in &self.reach {
            if !fields.contains(path) {
                fields.push(path.clone());
                labels.push((path.clone(), words.clone()));
            }
        }
        (fields, labels)
    }

    /// The help under the owner picker: what an owner is, or that no field of the collection can hold one.
    pub fn owner_help(&self) -> String {
        if offered_paths(&self.owners).is_empty() {
            t!("access-panel-owner-none", collection = isolate(&self.title))
        } else {
            t!("access-panel-owner-help")
        }
    }

    /// The words of a field for the hint of a rule, else its key.
    fn label_of(&self, key: &str) -> String {
        self.labels
            .iter()
            .chain(&self.reach)
            .find(|(k, _)| k == key)
            .map_or_else(|| key.to_string(), |(_, l)| l.clone())
    }
}

#[cfg(test)]
#[path = "panel_facts_tests.rs"]
mod tests;
