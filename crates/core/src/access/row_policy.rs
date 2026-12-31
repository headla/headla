//! Row policies: row-level rules compiled to `CREATE POLICY` on a collection's table.

use super::Grant;
use crate::items::variables::{names_a_variable, VariableSpec};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct RowPolicy {
    pub id: i64,
    pub role_id: String,
    pub collection: String,
    pub privilege: String,
    pub name: String,
    /// Which existing rows are visible / affected (filter JSON).
    #[serde(default)]
    pub using_expr: Option<Value>,
    /// What new or changed rows must satisfy (filter JSON).
    #[serde(default)]
    pub check_expr: Option<Value>,
}

impl RowPolicy {
    /// Whether the policy is about the signed-in person: its rows or its check name, at any depth, a variable that is
    /// (`{"_fn": "auth.uid"}`). A caller who is no person (an API token, a visitor, internal work) never meets such a policy (issue
    /// #578).
    pub fn is_about_the_signed_in_person(&self) -> bool {
        self.names(|variable| variable.is_about_the_signed_in_person())
    }

    /// Whether the rows of the policy change with the time alone: it names `now` or `today` at any depth (issue #1166).
    pub fn moves_with_time(&self) -> bool {
        self.names(|variable| variable.moves_with_time())
    }

    /// Whether its rows or its check name, at any depth, a variable that `is` true for.
    fn names(&self, is: fn(&dyn VariableSpec) -> bool) -> bool {
        [&self.using_expr, &self.check_expr]
            .into_iter()
            .flatten()
            .any(|rule| names_a_variable(rule, is))
    }

    /// Whether the policy is in force: its role holds an allow grant that counts ([`Grant::allows`], which the compiler asks too, issue
    /// #799) on its collection for its privilege. Only such a policy becomes a policy of the database, so only such a policy can
    /// refuse a write (issue #754).
    pub fn is_in_force(&self, grants: &[Grant]) -> bool {
        grants.iter().any(|g| {
            g.role_id == self.role_id
                && g.collection == self.collection
                && g.privilege == self.privilege
                && g.allows()
        })
    }
}

// New tests: the closest are those of `items/filter/variables/registry_tests.rs`, which read one value; whether a whole policy calls
// `auth.uid` at any depth is a question of the policy, so it is tested here.
#[cfg(test)]
mod tests {
    use super::RowPolicy;
    use serde_json::{json, Value};

    fn policy(using: Option<Value>, check: Option<Value>) -> RowPolicy {
        RowPolicy {
            id: 1,
            role_id: "author".into(),
            collection: "files".into(),
            privilege: "update".into(),
            name: "own files".into(),
            using_expr: using,
            check_expr: check,
        }
    }

    #[test]
    fn a_rule_about_the_signed_in_person_is_still_known_as_one() {
        let own = json!({"uploaded_by": {"_eq": {"_fn": "auth.uid"}}});
        assert!(policy(Some(own.clone()), None).is_about_the_signed_in_person());
        assert!(policy(None, Some(own.clone())).is_about_the_signed_in_person());
        let either = json!({"_or": [{"status": {"_eq": "draft"}}, own]});
        assert!(policy(Some(either), None).is_about_the_signed_in_person());
        let related = json!({"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}});
        assert!(policy(Some(related), None).is_about_the_signed_in_person());
    }

    /// Closest test: `a_rule_about_the_signed_in_person_is_still_known_as_one` above; it holds `auth.uid`, whose call has no key of its
    /// own. Here the keys decide too: a call that names no field of the list is no variable (issue #1138).
    #[test]
    fn a_rule_with_auth_person_is_about_the_signed_in_person() {
        let rule = |field: &str| json!({"_or": [{"contact_email": {"_eq": {"_fn": "auth.person", "field": field}}}]});
        assert!(policy(Some(rule("email")), None).is_about_the_signed_in_person());
        assert!(policy(None, Some(rule("last_name"))).is_about_the_signed_in_person());
        assert!(!policy(Some(rule("password_hash")), None).is_about_the_signed_in_person());
    }

    #[test]
    fn a_policy_that_never_calls_auth_uid_is_not_about_the_person() {
        let drafts = json!({"status": {"_eq": "draft"}});
        assert!(!policy(Some(drafts.clone()), Some(drafts)).is_about_the_signed_in_person());
        let text = json!({"status": {"_eq": "auth.uid"}, "role": {"_eq": {"_fn": "auth.role"}}});
        assert!(!policy(Some(text), None).is_about_the_signed_in_person());
        assert!(!policy(None, None).is_about_the_signed_in_person());
    }

    /// Issue #1166. Closest test: `a_rule_about_the_signed_in_person_is_still_known_as_one` above, about the person; a rule about the
    /// time is another question of the same expressions.
    #[test]
    fn a_rule_that_names_now_or_today_moves_with_time() {
        let from = |moment: Value| json!({"_or": [{"event": {"starts_at": {"_gte": moment}}}]});
        for call in [
            json!({"_fn": "now"}),
            json!({"_fn": "now", "offset": "-7d"}),
            json!({"_fn": "today"}),
            json!({"_fn": "today", "offset": "-1d"}),
        ] {
            assert!(policy(Some(from(call.clone())), None).moves_with_time());
            assert!(policy(None, Some(from(call))).moves_with_time());
        }
        for still in [
            json!("2026-01-01"),
            json!("now"),
            json!({"_fn": "auth.uid"}),
        ] {
            assert!(!policy(Some(from(still)), None).moves_with_time());
        }
    }

    // The closest test is `a_policy_that_never_calls_auth_uid_is_not_about_the_person` above; whether a policy is in force is a question
    // of the grants, not of its expressions, so it is a test of its own.
    /// Issue #754: a policy is in force only under an allow grant of its role on its collection for its privilege.
    #[test]
    fn a_policy_is_in_force_only_under_an_allow_grant_of_its_role() {
        let grant = |role: &str, collection: &str, privilege: &str, effect: &str| crate::Grant {
            id: 0,
            role_id: role.into(),
            collection: collection.into(),
            privilege: privilege.into(),
            effect: effect.into(),
            columns: None,
            presets: None,
        };
        let own = policy(None, None);
        assert!(own.is_in_force(&[grant("author", "files", "update", "allow")]));
        for other in [
            grant("editor", "files", "update", "allow"),
            grant("author", "articles", "update", "allow"),
            grant("author", "files", "delete", "allow"),
            grant("author", "files", "update", "deny"),
        ] {
            assert!(!own.is_in_force(&[other]));
        }
        let public = RowPolicy {
            role_id: crate::ANON_ROLE.into(),
            ..policy(None, None)
        };
        assert!(!public.is_in_force(&[grant(crate::ANON_ROLE, "files", "update", "deny")]));
        assert!(public.is_in_force(&[grant(crate::ANON_ROLE, "files", "update", "allow")]));
    }
}
