//! Which values the search for the cause of an error (`cause`) puts in place of an operand that reads an empty field.

use cel::Value;
use std::sync::Arc;

/// Which values an operand can have when the empty fields get one.
pub(super) enum Place {
    /// The value it has now: it reads no empty field, or it is refused whatever they hold.
    Fixed(Value),
    SameType,
    Anything,
}

impl Place {
    /// What the operand is tried with when it is `now`. Of the same type, an empty value takes every sample, and a list takes it in
    /// its members.
    pub(super) fn value(&self, now: &Value, sample: &Value) -> Value {
        match (self, now, sample) {
            (Place::Fixed(value), _, _) => value.clone(),
            (Place::SameType, Value::List(list), _) => {
                let members = list.iter().map(|member| self.value(member, sample));
                Value::List(Arc::new(members.collect()))
            }
            (Place::Anything, _, _)
            | (_, Value::Null, _)
            | (_, Value::Int(_) | Value::UInt(_) | Value::Float(_), Value::Float(_))
            | (_, Value::String(_), Value::String(_))
            | (_, Value::Bool(_), Value::Bool(_)) => sample.clone(),
            _ => now.clone(),
        }
    }
}
