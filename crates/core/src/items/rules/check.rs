//! What a data model change must pass: every formula and rule is read, uses only fields of its collection, works on a sample
//! of each field's kind, and the formulas have no cycle. Each refusal says which field and why.

use super::actions;
use super::{Rule, MAX_MESSAGE, MAX_RULES};
use crate::error::{ApiError, ApiResult};
use crate::items::expr::{Expression, Kind};
use crate::model::types::{json, FilterClass};
use crate::model::{Collection, Field};
use std::collections::BTreeMap;

/// The kind of value a field holds, as a formula reads it. A json field can hold any JSON value (its filters treat it as text).
pub(super) fn kind_of(f: &Field) -> Kind {
    match f.field_type.filter_class() {
        _ if !f.has_column() => Kind::Any,
        _ if f.field_type == json::TYPE => Kind::Json,
        FilterClass::Number => Kind::Number,
        FilterClass::Text => Kind::Text,
        FilterClass::Date => Kind::Date,
        FilterClass::Bool => Kind::Bool,
        FilterClass::Relation => Kind::Any,
    }
}

/// What the formulas and rules of a field are tried with.
struct Known {
    kinds: BTreeMap<String, Kind>,
    /// Neither the field nor one it reads changes. An error in a branch that no sample takes could be saved before issue #1832, so it
    /// stops only a change of these fields.
    stored: bool,
}

impl Known {
    fn of(c: &Collection, f: &Field, changed: &[&str]) -> Known {
        let named = c.fields.iter().map(|f| (f.field.clone(), kind_of(f)));
        Known {
            kinds: named.collect(),
            stored: !changed.contains(&f.field.as_str()) && !field_reads(f, changed),
        }
    }

    fn read(&self, src: &str) -> Result<Vec<Option<Kind>>, String> {
        let kinds = Expression::parse(src).and_then(|e| match self.stored {
            true => e.check_taken(&self.kinds),
            false => e.check(&self.kinds),
        });
        kinds.map_err(|e| e.to_string())
    }
}

/// Does a value of one of the `kinds` fit a field of kind `own`? (Text fits a date: dates are written as text.)
fn fits(kinds: &[Option<Kind>], own: Option<Kind>) -> bool {
    kinds.iter().any(|kind| match (*kind, own) {
        (Some(k), Some(o)) => k == o || o == Kind::Json || (k == Kind::Text && o == Kind::Date),
        _ => true,
    })
}

/// Each of the `kinds` once, as words for a refusal. A kind that is not known has no word: it fits everywhere, so it is never refused.
fn words(kinds: &[Option<Kind>]) -> String {
    let mut words: Vec<&str> = vec![];
    for word in kinds.iter().flatten().map(|kind| kind.word()) {
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words.join(" or ")
}

fn check_rule(r: &Rule, own: Option<Kind>, known: &Known) -> Result<(), String> {
    let action = actions::shared().get(&r.action).ok_or_else(|| {
        let ids: Vec<&str> = actions::shared().ids().collect();
        format!("The rule action must be one of: {}.", ids.join(", "))
    })?;
    let when = known
        .read(&r.when)
        .map_err(|e| format!("The condition of a {} rule: {e}", action.label()))?;
    if !fits(&when, Some(Kind::Bool)) {
        return Err(format!(
            "The condition of a {} rule must give true or false, not {}.",
            action.label(),
            words(&when)
        ));
    }
    match (&r.value, action.needs_value()) {
        (None, true) => return Err(format!("A {} rule needs a value.", action.label())),
        (Some(v), true) => {
            let kinds = known
                .read(v)
                .map_err(|e| format!("The value of a {} rule: {e}", action.label()))?;
            if !fits(&kinds, own) {
                return Err(format!(
                    "The value of a {} rule gives {}, which does not fit the type of this field.",
                    action.label(),
                    words(&kinds)
                ));
            }
        }
        _ => {}
    }
    if r.message
        .as_ref()
        .is_some_and(|m| m.chars().count() > MAX_MESSAGE)
    {
        return Err(format!("A message is at most {MAX_MESSAGE} characters."));
    }
    Ok(())
}

/// Does the rule give its field a value?
fn gives_value(r: &Rule) -> bool {
    let action = actions::shared().get(&r.action);
    action.is_some_and(|a| a.needs_value())
}

/// No rule of the field is judged on a value of its own when it has none.
fn check_own_value(f: &Field) -> ApiResult<()> {
    let mut used = f
        .rules
        .iter()
        .filter_map(|r| actions::shared().get(&r.action));
    match used.find(|a| actions::lacks_own_value(*a, f)) {
        Some(action) => Err(ApiError::field(f.field.clone(), format!(
            "A field that shows items linked to this one cannot have a {} rule: the item itself holds no value for it.",
            action.label()
        ))),
        None => Ok(()),
    }
}

/// The formula and rules of one field, in the data model `c` that has the field, after a change of the fields `changed`.
fn check_field(c: &Collection, f: &Field, changed: &[&str]) -> ApiResult<()> {
    let known = Known::of(c, f, changed);
    let refuse = |m: String| ApiError::field(f.field.clone(), m);
    let gives_to_none = |r: &Rule| {
        let action = actions::shared().get(&r.action);
        action.is_some_and(|a| actions::lacks_value_to_give(a, f))
    };
    if (f.formula.is_some() && !f.takes_worked_out_value()) || f.rules.iter().any(gives_to_none) {
        return Err(refuse(
            "Only a field that holds a value of its own can have a formula or give a value; the key, a link to a person and the links to other items cannot.".into(),
        ));
    }
    if let Some(src) = f.formula.as_deref() {
        if f.formula
            .as_deref()
            .is_some_and(|s| Expression::parse(s).is_ok_and(|e| e.fields().contains(&f.field)))
        {
            return Err(refuse("A formula cannot read its own field.".into()));
        }
        let kinds = known
            .read(src)
            .map_err(|e| refuse(format!("The formula: {e}")))?;
        if !fits(&kinds, Some(kind_of(f))) {
            let gives = words(&kinds);
            return Err(refuse(format!(
                "The formula gives {gives}, which does not fit the type of this field."
            )));
        }
    }
    if f.rules.len() > MAX_RULES {
        return Err(refuse(format!("A field has at most {MAX_RULES} rules.")));
    }
    f.rules
        .iter()
        .try_for_each(|r| check_rule(r, Some(kind_of(f)), &known).map_err(&refuse))
}

/// Takes the formula and the `set` rules off a link: one that was saved before these were refused (issues #1229 and #1438) does
/// nothing. A field that is no link keeps them.
pub fn drop_idle_values(f: &mut Field) {
    if f.is_link() {
        f.formula = None;
        f.rules.retain(|r| !gives_value(r));
    }
}

/// `c` without the idle formulas and `set` rules ([`drop_idle_values`]) of the fields that are not in `changed`.
fn without_idle_values(c: &Collection, changed: &[&str]) -> Collection {
    let mut c = c.clone();
    c.fields
        .iter_mut()
        .filter(|f| !changed.contains(&f.field.as_str()))
        .for_each(drop_idle_values);
    c
}

/// Every formula and rule of a collection whose fields are all new, and that the formulas do not read each other in a circle.
pub fn check_collection(c: &Collection) -> ApiResult<()> {
    let all: Vec<&str> = c.fields.iter().map(|f| f.field.as_str()).collect();
    check_change(c, &all)
}

/// [`check_collection`] for the data model `c` after a change that made or changed only the fields `changed` (none when a field was
/// removed). A rule on links that is refused since #1037 can still be stored on another field: it stops no change but one of its own
/// field, so it can be removed. So is a formula or a `set` rule on a link (issue #1229), and a circle through a rule (issue #1239). An
/// error in a branch that no sample takes (issue #1832) stops a change of its own field and of those it reads.
pub fn check_change(c: &Collection, changed: &[&str]) -> ApiResult<()> {
    c.fields
        .iter()
        .filter(|f| changed.contains(&f.field.as_str()))
        .try_for_each(check_own_value)?;
    let c = &without_idle_values(c, changed);
    c.fields
        .iter()
        .try_for_each(|f| check_field(c, f, changed))?;
    check_circle(c, changed)
}

/// No value waits for itself through a formula. A circle that needs a rule could be saved before issue #1239: it stops only a change of
/// a field in it. A model import that makes the fields of the circle is such a change, so it is refused as a whole.
fn check_circle(c: &Collection, changed: &[&str]) -> ApiResult<()> {
    let circle = super::order::circle(c);
    let names: Vec<&str> = circle.iter().map(|f| f.field.as_str()).collect();
    let ruled = circle.iter().any(|f| f.rules.iter().any(gives_value));
    let Some(first) = names.first() else {
        return Ok(());
    };
    if ruled && !names.iter().any(|name| changed.contains(name)) {
        return Ok(());
    }
    let what = if ruled {
        "formulas and rules"
    } else {
        "formulas"
    };
    let names = names.join(", ");
    let said = format!("These {what} read each other in a circle: {names}.");
    Err(ApiError::field(*first, said))
}

/// Does the expression read one of the fields `names`? It is parsed once, however many there are.
fn reads(src: &str, names: &[&str]) -> bool {
    Expression::parse(src).is_ok_and(|e| e.fields().iter().any(|f| names.contains(&f.as_str())))
}

/// Does the condition or the value of the rule read one of the fields `names`?
pub(super) fn rule_reads(r: &Rule, names: &[&str]) -> bool {
    reads(&r.when, names) || r.value.as_deref().is_some_and(|src| reads(src, names))
}

/// Does the formula or a rule of the field `f` read one of the fields `names`?
fn field_reads(f: &Field, names: &[&str]) -> bool {
    let formula = f.formula.as_deref().is_some_and(|src| reads(src, names));
    formula || f.rules.iter().any(|r| rule_reads(r, names))
}

/// The field of `c` whose formula or rule reads the field `name`, if one does (a rename of `name` would leave it reading nothing).
pub fn reader_of<'a>(c: &'a Collection, name: &str) -> Option<&'a str> {
    let reader = c.fields.iter().find(|f| field_reads(f, &[name]));
    reader.map(|f| f.field.as_str())
}
