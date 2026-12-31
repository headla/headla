//! `auth.person`: a field of the signed-in person (`{"_fn": "auth.person", "field": "email"}`, issue #1138).

use serde_json::{Map, Value};

crate::registry_entry! {
    /// The variable.
    AuthPerson: "auth.person", order 15
}

/// The fields of a person a rule can name: a fixed list, so a rule never reads another column of the people table. The claims of
/// a request hold each of them (`rls/claims.rs` of `headla-db`).
pub const FIELDS: [&str; 3] = ["email", "first_name", "last_name"];

/// The field of [`FIELDS`] that the key `field` names, as the list writes it. None for anything else.
pub fn listed_field(named: &Value) -> Option<&'static str> {
    FIELDS.into_iter().find(|field| named == field)
}

impl super::VariableSpec for AuthPerson {
    fn label(&self) -> &'static str {
        "a field of the signed-in person"
    }

    fn example(&self) -> &'static str {
        r#"{"status": {"_eq": {"_fn": "auth.person", "field": "email"}}}"#
    }

    fn is_about_the_signed_in_person(&self) -> bool {
        true
    }

    fn matches_nothing_when_empty(&self) -> bool {
        true
    }

    fn accepts(&self, options: &Map<String, Value>) -> bool {
        options.len() == 1 && options.get("field").and_then(listed_field).is_some()
    }

    fn takes(&self) -> String {
        format!("\"field\" ({}) and no other key", super::one_of(&FIELDS))
    }
}
