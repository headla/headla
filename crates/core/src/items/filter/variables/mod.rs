//! The variables a rule or filter can name in place of a fixed value (`{"_fn": "auth.uid"}`, issue #1094): one module per variable
//! in this folder, each with `pub static ENTRY` of a type that implements [`VariableSpec`]; the list is generated from the folder
//! (`headla-registry-build`), so a new variable is a new file here (and one in `headla-db` with its SQL) and edits no existing
//! one. The filter JSON is public API, so the ids never change.

use crate::registry::{Entry, Registry};
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// What a variable stands for: one value, or a list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariableKind {
    /// One value, compared like a fixed one.
    One,
    /// A list, which only `_in` and `_not_in` take.
    List,
}

/// A variable of the filter language.
pub trait VariableSpec: Entry {
    /// What a person reads for it.
    fn label(&self) -> &'static str;

    /// A whole filter that names it, as JSON text, on the fields `status` (text), `seen` (a date and time) and `code` (a UUID): the page
    /// `docs/reference/access-rules.md` shows it, and a test compiles it.
    fn example(&self) -> &'static str;

    /// One value or a list.
    fn kind(&self) -> VariableKind {
        VariableKind::One
    }

    /// Is a rule that names it about the signed-in person? A caller who is no person never meets such a rule (issue #578).
    fn is_about_the_signed_in_person(&self) -> bool {
        false
    }

    /// Does every comparison with it fail while it has no value, `_neq` too (where a null otherwise counts as different)? A rule then
    /// shows nothing to a caller it has no value for (issue #1138).
    fn matches_nothing_when_empty(&self) -> bool {
        false
    }

    /// Does its value change with the time alone? An answer that depends on it is then never kept in the cache, where rows would
    /// stay readable after their time is over (issue #1166).
    fn moves_with_time(&self) -> bool {
        false
    }

    /// Are these the keys the variable declares, with values it reads? They are the keys of the object beside `_fn`. A variable
    /// that takes none refuses any.
    fn accepts(&self, options: &Map<String, Value>) -> bool {
        options.is_empty()
    }

    /// The keys it takes beside `_fn`, as the refusal of a call that [`VariableSpec::accepts`] turns down says them.
    fn takes(&self) -> String {
        "no other key".into()
    }
}

include!(concat!(env!("OUT_DIR"), "/variables.rs"));

/// The built-in variables as one shared registry.
pub fn shared() -> &'static Registry<dyn VariableSpec> {
    static SHARED: OnceLock<Registry<dyn VariableSpec>> = OnceLock::new();
    SHARED.get_or_init(|| Registry::new(entries()))
}

/// The ids of the variables as a sentence lists them: `auth.uid, auth.role, auth.roles or now`.
pub fn listed() -> String {
    one_of(&shared().ids().collect::<Vec<_>>())
}

/// `names` as a sentence lists a choice of them: `a, b or c`.
fn one_of(names: &[&str]) -> String {
    names
        .split_last()
        .map(|(last, rest)| format!("{} or {last}", rest.join(", ")))
        .unwrap_or_default()
}

/// The variable whose id stands under `_fn`, whatever its other keys are.
fn called(v: &Value) -> Option<&'static dyn VariableSpec> {
    shared().get(v.get("_fn")?.as_str()?)
}

/// Why `call`, an object with `_fn` that [`variable_of`] does not read, is refused: its keys are wrong, or no variable has its name.
pub fn refusal_of(call: &Value) -> String {
    match called(call) {
        Some(variable) => format!("{} takes {}.", variable.id(), variable.takes()),
        None => format!("Unknown function; use {}.", listed()),
    }
}

/// The variable `v` names: `{"_fn": "<id>"}` with only the keys that variable declares. None for anything else.
pub fn variable_of(v: &Value) -> Option<&'static dyn VariableSpec> {
    let object = v.as_object()?;
    let variable = called(v)?;
    let mut options = object.clone();
    options.remove("_fn");
    variable.accepts(&options).then_some(variable)
}

/// Does filter JSON name, at any depth, a variable that `is` true for?
pub fn names_a_variable(v: &Value, is: fn(&dyn VariableSpec) -> bool) -> bool {
    if variable_of(v).is_some_and(is) {
        return true;
    }
    match v {
        Value::Object(m) => m.values().any(|v| names_a_variable(v, is)),
        Value::Array(list) => list.iter().any(|v| names_a_variable(v, is)),
        _ => false,
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
