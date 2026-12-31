//! `auth.role`: the word `authenticated` for a signed-in person, `anon` for any other caller. It is no id of a role.

crate::registry_entry! {
    /// The variable.
    AuthRole: "auth.role", order 20
}

impl super::VariableSpec for AuthRole {
    fn label(&self) -> &'static str {
        "the role of the caller"
    }

    fn example(&self) -> &'static str {
        r#"{"status": {"_eq": {"_fn": "auth.role"}}}"#
    }
}
