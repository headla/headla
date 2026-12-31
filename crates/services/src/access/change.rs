//! What a request gives for a new role.

/// A new role; it gets its rights only through grants and through the role it is based on.
#[derive(Debug, Clone)]
pub struct NewRole {
    pub name: String,
    pub description: String,
    /// "May use the admin" (issue #1119).
    pub admin_access: bool,
    /// The id or key of the role it is based on (issue #1198).
    pub based_on: Option<String>,
    /// The networks its people and tokens may come from (issue #1272); empty: any address.
    pub ip_allow: Vec<String>,
}
