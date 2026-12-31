//! `auth.roles`: the roles of the caller, a list.

crate::registry_entry! {
    /// The variable.
    AuthRoles: "auth.roles", order 30
}

impl super::VariableSpec for AuthRoles {
    fn label(&self) -> &'static str {
        "the roles of the caller"
    }

    fn example(&self) -> &'static str {
        r#"{"status": {"_in": {"_fn": "auth.roles"}}}"#
    }

    fn kind(&self) -> super::VariableKind {
        super::VariableKind::List
    }
}
