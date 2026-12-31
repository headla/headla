//! The rule builder's model (issue #106): a rule is a list of conditions, each a field, a condition word and a value, all of which must
//! match. It is the filter a row policy holds (`{field: {_eq: value}}`, several joined by `_and`), so the panel shows plain rows and the
//! server keeps the filter. A field of a related item is a dotted path (`author.user_id`). A filter the builder cannot show (an `_or`, two
//! operators on one field) stays as text (`Scope::Custom`). Pure logic, so it is unit-tested.

use crate::i18n::{isolate, t};
use serde_json::{json, Map, Value};

/// The condition words of a row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Is,
    IsNot,
    Contains,
    IsEmpty,
    IsNotEmpty,
    Before,
    After,
}

impl Op {
    pub const ALL: [Op; 7] = [
        Op::Is,
        Op::IsNot,
        Op::Contains,
        Op::IsEmpty,
        Op::IsNotEmpty,
        Op::Before,
        Op::After,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Op::Is => "is",
            Op::IsNot => "is_not",
            Op::Contains => "contains",
            Op::IsEmpty => "is_empty",
            Op::IsNotEmpty => "is_not_empty",
            Op::Before => "before",
            Op::After => "after",
        }
    }

    pub fn from_key(key: &str) -> Option<Op> {
        Op::ALL.into_iter().find(|o| o.key() == key)
    }

    /// The operator of the filter this word stands for.
    pub fn operator(self) -> &'static str {
        match self {
            Op::Is => "_eq",
            Op::IsNot => "_neq",
            Op::Contains => "_contains",
            Op::IsEmpty => "_is_empty",
            Op::IsNotEmpty => "_not_empty",
            Op::Before => "_lt",
            Op::After => "_gt",
        }
    }

    pub fn from_operator(operator: &str) -> Option<Op> {
        Op::ALL.into_iter().find(|o| o.operator() == operator)
    }

    /// Does the word need a value after it (is empty and is not empty do not)?
    pub fn needs_value(self) -> bool {
        !matches!(self, Op::IsEmpty | Op::IsNotEmpty)
    }

    pub fn label(self) -> String {
        match self {
            Op::Is => t!("access-op-is"),
            Op::IsNot => t!("access-op-is-not"),
            Op::Contains => t!("access-op-contains"),
            Op::IsEmpty => t!("access-op-is-empty"),
            Op::IsNotEmpty => t!("access-op-is-not-empty"),
            Op::Before => t!("access-op-before"),
            Op::After => t!("access-op-after"),
        }
    }
}

/// What a condition compares with: a text (or number), or the person who is signed in.
#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Text(String),
    Me,
}

/// One row of the builder.
#[derive(Clone, PartialEq, Debug)]
pub struct Cond {
    pub field: String,
    pub op: Op,
    pub value: Val,
}

impl Cond {
    /// The row a rule starts with: the first field, "is", nothing yet.
    pub fn start(fields: &[String]) -> Cond {
        let field = fields
            .iter()
            .find(|f| *f == "status")
            .or_else(|| fields.first())
            .cloned()
            .unwrap_or_default();
        Cond {
            field,
            op: Op::Is,
            value: Val::Text(String::new()),
        }
    }
}

/// The value that stands for the signed-in person in a filter.
fn me() -> Value {
    json!({ "_fn": "auth.uid" })
}

/// The words for the signed-in person (what the value box shows and the sentences say).
pub fn me_words() -> String {
    t!("access-rule-me")
}

fn value_json(c: &Cond) -> Value {
    match &c.value {
        _ if !c.op.needs_value() => Value::Bool(true),
        Val::Me => me(),
        Val::Text(s) => {
            let number = s.trim().parse::<f64>().ok().filter(|n| n.is_finite());
            match (c.op, number) {
                (Op::Before | Op::After, Some(_)) => {
                    serde_json::from_str(s.trim()).unwrap_or_else(|_| Value::String(s.clone()))
                }
                _ => Value::String(s.clone()),
            }
        }
    }
}

/// The filter a rule stands for; what is missing from a row is the message to show.
pub fn to_filter(conds: &[Cond]) -> Result<Value, String> {
    if conds.is_empty() {
        return Err(t!("access-rule-need-condition"));
    }
    let mut parts = vec![];
    for c in conds {
        if c.field.trim().is_empty() {
            return Err(t!("access-rule-need-field"));
        }
        let blank = matches!(&c.value, Val::Text(s) if s.trim().is_empty());
        if c.op.needs_value() && blank {
            return Err(t!("access-rule-need-value", field = isolate(&c.field)));
        }
        let mut o = Map::new();
        o.insert(c.op.operator().into(), value_json(c));
        parts.push(nested(c.field.trim(), Value::Object(o)));
    }
    Ok(match parts.len() {
        1 => parts.remove(0),
        _ => json!({ "_and": parts }),
    })
}

/// `a.b` around a condition: `{a: {b: condition}}`.
pub fn nested(path: &str, condition: Value) -> Value {
    path.rsplit('.')
        .fold(condition, |inner, key| json!({ key: inner }))
}

/// One `{field: {operator: value}}` as a row (the field may be a path into a related item); None for anything the builder cannot show.
fn row_of(field: &str, v: &Value) -> Option<Cond> {
    let o = v.as_object().filter(|o| o.len() == 1)?;
    let (operator, value) = o.iter().next()?;
    if !operator.starts_with('_') {
        return row_of(&format!("{field}.{operator}"), value);
    }
    let op = Op::from_operator(operator)?;
    let value = if !op.needs_value() {
        (value == &Value::Bool(true)).then(|| Val::Text(String::new()))?
    } else if value == &me() {
        Val::Me
    } else {
        match value {
            Value::String(s) => Val::Text(s.clone()),
            Value::Number(n) => Val::Text(n.to_string()),
            _ => return None,
        }
    };
    (!field.starts_with('_') && !field.contains("._")).then(|| Cond {
        field: field.to_string(),
        op,
        value,
    })
}

fn rows_of(o: &Map<String, Value>) -> Option<Vec<Cond>> {
    o.iter().map(|(f, v)| row_of(f, v)).collect()
}

/// The rows of a filter the builder can show: fields with one operator each, or an `_and` of them.
pub fn parse(filter: &Value) -> Option<Vec<Cond>> {
    let o = filter.as_object().filter(|o| !o.is_empty())?;
    if let Some(list) = o.get("_and").filter(|_| o.len() == 1) {
        let mut all = vec![];
        for item in list.as_array()? {
            all.extend(rows_of(item.as_object()?)?);
        }
        return (!all.is_empty()).then_some(all);
    }
    rows_of(o)
}

/// The first condition that still has no value (a word that needs one, and nothing typed or picked): the rule is not finished.
pub fn missing(conds: &[Cond]) -> Option<&Cond> {
    conds
        .iter()
        .find(|c| c.op.needs_value() && matches!(&c.value, Val::Text(s) if s.trim().is_empty()))
}

/// The words of a field (no value) or of a value of a field, as the person knows them: the label of the field and the text of its choice.
pub type Names<'a> = &'a dyn Fn(&str, Option<&str>) -> String;

/// A value in words: the signed-in person, or the text in quotes.
fn value_words(field: &str, v: &Val, names: Names) -> String {
    match v {
        Val::Me => me_words(),
        Val::Text(s) if s.trim().is_empty() => t!("access-rule-pick-value"),
        Val::Text(s) => format!("“{}”", isolate(&names(field, Some(s)))),
    }
}

/// The rule in words with the keys as they are: "status is not “published” and author is the signed-in person".
pub fn words(conds: &[Cond]) -> String {
    words_by(conds, &|field, value| value.unwrap_or(field).to_string())
}

/// The rule in words with the labels of the fields and the texts of their choices: "Status is not “Published”".
pub fn words_by(conds: &[Cond], names: Names) -> String {
    let each: Vec<String> = conds
        .iter()
        .map(|c| {
            let field = isolate(&names(&c.field, None));
            if c.op.needs_value() {
                format!(
                    "{} {} {}",
                    field,
                    c.op.label(),
                    value_words(&c.field, &c.value, names)
                )
            } else {
                format!("{} {}", field, c.op.label())
            }
        })
        .collect();
    each.join(&format!(" {} ", t!("access-rule-and")))
}

#[cfg(test)]
#[path = "rule_tests.rs"]
mod tests;
