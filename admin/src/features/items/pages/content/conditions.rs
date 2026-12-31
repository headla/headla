//! What the filter builder offers for a field (issue #40): the conditions that fit the kind of its values (words, numbers, days, choices, yes or
//! no, a linked item), how many values each takes, and whether the values typed make a condition that can be added. The kind of values is the
//! filter class of the field's type (`headla_core`), so a new type says its own.

use super::filters::{Filter, LAST_DAYS};
use crate::app::state::{CollectionInfo, FieldInfo};
use crate::i18n::{key, text};
use headla_core::model::types::FilterClass;
use headla_core::time::Date;
use headla_core::FieldType;

/// What a field's values are, for the builder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Text,
    Number,
    Date,
    /// A short text that has fixed choices.
    Choice,
    Bool,
    /// A link, with the kind of key of the collection it points at when the admin knows it (issue #509).
    Relation(Option<headla_core::model::id_types::KeyKind>),
}

/// The class of a field.
pub fn class_of(f: &FieldInfo) -> Class {
    let class = FieldType::from_api(&f.kind).map_or(FilterClass::Text, FieldType::filter_class);
    match class {
        FilterClass::Number => Class::Number,
        FilterClass::Date => Class::Date,
        FilterClass::Bool => Class::Bool,
        FilterClass::Relation => Class::Relation(f.related_key),
        FilterClass::Text if !f.choices.is_empty() => Class::Choice,
        FilterClass::Text => Class::Text,
    }
}

/// One condition a person can pick: the operator and the key of its words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Condition {
    pub op: &'static str,
    label: &'static str,
}

impl Condition {
    /// How it reads in the list and in a chip: "is before".
    pub fn label(&self) -> String {
        text(self.label, &[])
    }
}

const fn c(op: &'static str, label: &'static str) -> Condition {
    Condition { op, label }
}

const EMPTY: Condition = c("_is_null", key!("items-filter-is-empty"));
const NOT_EMPTY: Condition = c("_not_null", key!("items-filter-is-not-empty"));

const TEXT: [Condition; 5] = [
    c("_contains_any_case", key!("items-filter-contains")),
    c("_eq", key!("items-filter-is")),
    c("_starts_with", key!("items-filter-starts-with")),
    EMPTY,
    NOT_EMPTY,
];
const NUMBER: [Condition; 7] = [
    c("_eq", key!("items-filter-equals")),
    c("_neq", key!("items-filter-does-not-equal")),
    c("_lt", key!("items-filter-less-than")),
    c("_gt", key!("items-filter-more-than")),
    c("_between", key!("items-filter-between")),
    EMPTY,
    NOT_EMPTY,
];
const DATE: [Condition; 6] = [
    c("_lt", key!("items-filter-before")),
    c("_gt", key!("items-filter-after")),
    c("_between", key!("items-filter-between")),
    c(LAST_DAYS, key!("items-filter-last-days")),
    EMPTY,
    NOT_EMPTY,
];
const CHOICE: [Condition; 5] = [
    c("_eq", key!("items-filter-is")),
    c("_neq", key!("items-filter-is-not")),
    c("_in", key!("items-filter-is-any-of")),
    EMPTY,
    NOT_EMPTY,
];
const BOOL: [Condition; 2] = [c("_eq", key!("items-filter-is")), EMPTY];
const RELATION: [Condition; 3] = [
    c("_eq", key!("items-filter-is")),
    c("_in", key!("items-filter-is-any-of")),
    EMPTY,
];

/// The conditions for a class, in the order they are offered; the first is the one a new filter starts with.
pub fn conditions(class: Class) -> &'static [Condition] {
    match class {
        Class::Text => &TEXT,
        Class::Number => &NUMBER,
        Class::Date => &DATE,
        Class::Choice => &CHOICE,
        Class::Bool => &BOOL,
        Class::Relation(_) => &RELATION,
    }
}

/// How many values a condition takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    None,
    One,
    Two,
    Many,
}

pub fn shape_of(op: &str) -> Shape {
    match op {
        "_between" | "_not_between" => Shape::Two,
        "_in" | "_not_in" => Shape::Many,
        op if Filter::takes_value(op) => Shape::One,
        _ => Shape::None,
    }
}

/// The values of `filter` on the field `f`, as the choices of the field name them. The key of a linked item has other spellings that the
/// server reads as the same key (an upper-case UUID, `007`, a space beside it): here each key has its one spelling, and a list names it once.
/// A text that is no key of the linked collection stays as it is.
pub fn values_on(filter: &Filter, f: &FieldInfo) -> Vec<String> {
    let values = filter.values();
    if !matches!(class_of(f), Class::Relation(_)) {
        return values;
    }
    let mut out: Vec<String> = vec![];
    for value in values {
        let key = f.link_key(&value).map_or(value, |k| k.to_string());
        if shape_of(&filter.op) != Shape::Many || !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// Is this text a number?
fn is_number(s: &str) -> bool {
    s.trim().parse::<f64>().is_ok_and(f64::is_finite)
}

/// Is one value fine for the class and the condition?
fn value_fits(class: Class, op: &str, v: &str) -> bool {
    let v = v.trim();
    if v.is_empty() {
        return false;
    }
    match (class, op) {
        (Class::Date, LAST_DAYS) => v.parse::<u32>().is_ok_and(|n| (1..=3650).contains(&n)),
        (Class::Number, _) => is_number(v),
        (Class::Date, _) => Date::parse_iso(v).is_some(),
        (Class::Bool, _) => v == "true" || v == "false",
        // A key of the linked collection's kind, as the server checks it; any key when that kind is not known.
        (Class::Relation(kind), _) => crate::app::state::link_key(kind, v).is_some(),
        (Class::Text | Class::Choice, _) => true,
    }
}

/// Can a condition with these values be added? Nothing is added with a value that is missing or not of the kind of the field.
pub fn is_valid(class: Class, op: &str, values: &[String]) -> bool {
    match shape_of(op) {
        Shape::None => true,
        Shape::One => values.len() == 1 && value_fits(class, op, &values[0]),
        Shape::Two => values.len() == 2 && values.iter().all(|v| value_fits(class, op, v)),
        Shape::Many => !values.is_empty() && values.iter().all(|v| value_fits(class, op, v)),
    }
}

/// The field a new filter starts on: the first one that is not the key and not hidden, so not a stamp Headla fills in.
pub fn first_field(info: &CollectionInfo) -> Option<&FieldInfo> {
    info.readable_fields()
        .find(|f| !f.primary && !f.hidden && !f.no_column())
}

/// The fields a filter may be on: those with a column, other than the ones that are hidden.
pub fn filterable(info: &CollectionInfo) -> Vec<&FieldInfo> {
    info.readable_fields()
        .filter(|f| !f.no_column() && (!f.hidden || f.primary))
        .collect()
}

#[cfg(test)]
#[path = "conditions_tests.rs"]
mod tests;
