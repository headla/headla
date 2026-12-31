//! Grants: role x collection (or system resource) x privilege -> allow or deny.

use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One privilege: the word stored and sent, the verb a sentence says it with ("may only change …"), and the SQL command a row
/// policy of the database is for.
#[derive(Debug)]
pub struct Privilege {
    pub word: &'static str,
    pub verb: &'static str,
    pub sql: &'static str,
}

/// The privilege to read rows.
pub const SELECT: &str = "select";
/// The privilege to add rows.
pub const INSERT: &str = "insert";
/// The privilege to change rows.
pub const UPDATE: &str = "update";
/// The privilege to remove rows.
pub const DELETE: &str = "delete";

/// The registry of privileges (issues #754, #799): every privilege, its verb and its SQL command, in one place.
const REGISTRY: [Privilege; 4] = [
    Privilege {
        word: SELECT,
        verb: "read",
        sql: "SELECT",
    },
    Privilege {
        word: INSERT,
        verb: "add",
        sql: "INSERT",
    },
    Privilege {
        word: UPDATE,
        verb: "change",
        sql: "UPDATE",
    },
    Privilege {
        word: DELETE,
        verb: "remove",
        sql: "DELETE",
    },
];

/// The words of the registry, in its order.
pub const PRIVILEGES: [&str; 4] = words();

const fn words() -> [&'static str; 4] {
    let mut out = [""; 4];
    let mut i = 0;
    while i < REGISTRY.len() {
        out[i] = REGISTRY[i].word;
        i += 1;
    }
    out
}

/// Every privilege of the registry, in its order.
pub fn privileges() -> &'static [Privilege] {
    &REGISTRY
}

/// The verb of a privilege, or None for a word that is no privilege.
pub fn verb_of(word: &str) -> Option<&'static str> {
    REGISTRY.iter().find(|p| p.word == word).map(|p| p.verb)
}

/// The effect of a grant that lets its role do what it names.
const ALLOW: &str = "allow";
/// The effect of a grant that keeps its role from what it names.
const DENY: &str = "deny";

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Grant {
    pub id: i64,
    pub role_id: String,
    pub collection: String,
    pub privilege: String,
    pub effect: String,
    /// None = all columns.
    #[serde(default)]
    pub columns: Option<Vec<String>>,
    /// The fields an allow grant for create or update fills in when a request leaves them out, each with its value: a fixed one,
    /// `{"_fn": "auth.uid"}` or `{"_fn": "now"}` (issue #1172). None = none. `headla-access` applies them (`presets.rs`).
    #[serde(default)]
    pub presets: Option<Map<String, Value>>,
}

/// Where the presets of a grant that is saved come from (issue #1411).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetSource {
    /// The grant as it is given, which has none when it names none.
    Given,
    /// The request does not mention them: an allow grant that replaces an allow keeps those stored at the moment it is written, any
    /// other grant has none.
    Stored,
}

impl Grant {
    /// A grant of `privilege` on every column of `coll` to `role`, with `effect` (`allow` or `deny`), not stored yet (id 0).
    pub fn whole(role: &str, coll: &str, privilege: &str, effect: &str) -> Grant {
        Grant {
            id: 0,
            role_id: role.into(),
            collection: coll.into(),
            privilege: privilege.into(),
            effect: effect.into(),
            columns: None,
            presets: None,
        }
    }

    /// Does this grant count? A deny on the public role, stored before issue #576, does not: everyone who signs in holds the
    /// public grants, so it would shut out all of them. New ones are refused.
    pub fn applies(&self) -> bool {
        !(self.effect == DENY && self.role_id == super::ANON_ROLE)
    }
    /// Is this an allow grant that counts? The one rule of the compiler (a permissive policy of the database) and of the row
    /// policies in force (issue #799).
    pub fn allows(&self) -> bool {
        self.applies() && self.effect == ALLOW
    }
    /// Is this a deny grant that counts? The compiler makes it a restrictive policy of the database.
    pub fn denies(&self) -> bool {
        self.applies() && self.effect == DENY
    }
    /// Does every caller hold this grant? See [`is_shared`].
    pub fn is_shared_read(&self) -> bool {
        is_shared(&self.role_id, &self.privilege)
    }
}

/// The privilege of the public role's grants that every caller holds (issues #576, #744): signing in never takes away what
/// the public may read, and nothing more of the public role comes along. The server check, the policy file and the row
/// policies all ask [`is_shared`] or [`is_shared_privilege`], so they never disagree (issue #767).
const SHARED_PRIVILEGE: &str = "select";

/// Are the public role's grants of `privilege` held by every caller? Only its read grants.
pub fn is_shared_privilege(privilege: &str) -> bool {
    privilege == SHARED_PRIVILEGE
}

/// Does every caller hold the grants of `role` for `privilege`? Only the public role's read grants.
pub fn is_shared(role: &str, privilege: &str) -> bool {
    role == super::ANON_ROLE && is_shared_privilege(privilege)
}

/// One of the four privileges, as a static string.
pub fn privilege_of(word: &str) -> Option<&'static str> {
    PRIVILEGES.iter().copied().find(|p| *p == word)
}

/// One of the registry's privileges, or a 400 that names them all (issue #799).
pub fn check_privilege(word: &str) -> ApiResult<&'static str> {
    let [rest @ .., last] = PRIVILEGES;
    privilege_of(word).ok_or_else(|| {
        ApiError::invalid_payload(format!("Privilege must be {} or {last}.", rest.join(", ")))
    })
}

#[cfg(test)]
mod tests {
    /// Issue #754: every privilege of the registry has the verb a sentence says it with.
    #[test]
    fn every_privilege_has_a_verb() {
        for p in super::PRIVILEGES {
            assert!(super::verb_of(p).is_some_and(|v| !v.is_empty()), "{p}");
        }
        let verbs = ["select", "insert", "update", "delete"].map(super::verb_of);
        assert_eq!(
            verbs,
            [Some("read"), Some("add"), Some("change"), Some("remove")]
        );
        assert_eq!(super::verb_of("read"), None);
        // Issue #799: the SQL command of a row policy comes from the registry too.
        let commands: Vec<&str> = super::privileges().iter().map(|p| p.sql).collect();
        assert_eq!(commands, ["SELECT", "INSERT", "UPDATE", "DELETE"]);
    }

    #[test]
    fn privileges() {
        assert_eq!(super::privilege_of("update"), Some("update"));
        // Issue #799: the refusal names the registry's words.
        let refused = super::check_privilege("read").err();
        let said = "Privilege must be select, insert, update or delete.";
        assert_eq!(refused, Some(super::ApiError::invalid_payload(said)));
    }

    /// Issue #576: a deny on the public role, stored before the rule, no longer applies; every other grant does.
    #[test]
    fn a_public_deny_no_longer_applies() {
        let grant = |role: &str, effect: &str| super::Grant {
            id: 0,
            role_id: role.into(),
            collection: "articles".into(),
            privilege: "select".into(),
            effect: effect.into(),
            columns: None,
            presets: None,
        };
        assert!(!grant(crate::ANON_ROLE, "deny").applies());
        assert!(grant(crate::ANON_ROLE, "allow").applies());
        assert!(grant("editor", "deny").applies());
        assert!(grant(crate::AUTHENTICATED_ROLE, "deny").applies());
        // Issue #799: one predicate each for an allow and a deny that count, asked by the compiler and the row policies alike.
        let counts = |g: super::Grant| (g.allows(), g.denies());
        assert_eq!(counts(grant(crate::ANON_ROLE, "deny")), (false, false));
        assert_eq!(counts(grant(crate::ANON_ROLE, "allow")), (true, false));
        assert_eq!(counts(grant("editor", "deny")), (false, true));
        assert_eq!(counts(grant("editor", "maybe")), (false, false));
    }

    /// Issue #767: the one rule of which grants every caller holds, asked by the server check, the policy file and the row
    /// policies alike: only the public role's read grants. Closest test: `a_public_deny_no_longer_applies` above, which
    /// cannot be extended: it is about the effect of a grant, this rule about its privilege.
    #[test]
    fn only_the_public_read_grants_are_shared() {
        let grant =
            |role: &str, privilege: &str| super::Grant::whole(role, "articles", privilege, "allow");
        assert!(grant(crate::ANON_ROLE, "select").is_shared_read());
        for p in ["insert", "update", "delete"] {
            assert!(!grant(crate::ANON_ROLE, p).is_shared_read(), "{p}");
            assert!(!super::is_shared_privilege(p), "{p}");
        }
        assert!(super::is_shared_privilege("select"));
        let read = grant("editor", "select");
        assert!(read.allows() && read.collection == "articles" && read.role_id == "editor");
        assert!(!grant(crate::AUTHENTICATED_ROLE, "select").is_shared_read());
        assert!(!grant("editor", "select").is_shared_read());
    }
}
