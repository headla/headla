//! `auth.uid`: the id of the signed-in person.

crate::registry_entry! {
    /// The variable.
    AuthUid: "auth.uid", order 10
}

impl super::VariableSpec for AuthUid {
    fn label(&self) -> &'static str {
        "the signed-in person"
    }

    fn example(&self) -> &'static str {
        r#"{"code": {"_eq": {"_fn": "auth.uid"}}}"#
    }

    fn is_about_the_signed_in_person(&self) -> bool {
        true
    }
}
