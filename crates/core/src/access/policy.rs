//! Access policies (issue #1118): a named, reusable set of permissions. A policy has no members, no key and no settings, and it is
//! never an administrator; on its own it gives nobody anything.

use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct AccessPolicy {
    /// A UUID, made like the id of a role; immutable. No role has the same id.
    pub id: String,
    /// Unique among the policies and the roles together.
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// A change to an access policy; None leaves a value as it is.
#[derive(Default, Debug, Clone)]
pub struct AccessPolicyPatch {
    pub name: Option<String>,
    pub description: Option<String>,
}
