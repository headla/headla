//! A row policy as it will be stored: the request body merged over the current policy.

use super::holder_id;
use headla_core::items::{check_policy_filter, told};
use headla_core::*;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct RowPolicyDraft {
    /// The id of the role or access policy the rule belongs to.
    pub role: String,
    pub collection: String,
    pub privilege: String,
    pub name: String,
    pub using: Option<Value>,
    pub check: Option<Value>,
}

fn empty_expr(v: &Value) -> bool {
    v.is_null() || v.as_object().map(|o| o.is_empty()).unwrap_or(false)
}

/// A text field from the body, else the current value.
fn text(body: &Value, key: &str, old: Option<&str>) -> String {
    body.get(key)
        .and_then(|v| v.as_str())
        .or(old)
        .unwrap_or_default()
        .to_string()
}

/// An expression from the body (`{}` or null clears it), else the current one.
fn expr(body: &Value, key: &str, old: Option<&Value>) -> Option<Value> {
    match body.get(key) {
        Some(v) if empty_expr(v) => None,
        Some(v) => Some(v.clone()),
        None => old.cloned(),
    }
}

impl RowPolicyDraft {
    /// Merge `body` over policy `id` (None = new) and check the role, collection,
    /// privilege and name. The expressions are compiled by the database layer.
    pub fn from_body(snap: &Snapshot, id: Option<i64>, body: &Value) -> ApiResult<RowPolicyDraft> {
        let current = id.and_then(|i| snap.row_policies.iter().find(|p| p.id == i));
        if id.is_some() && current.is_none() {
            return Err(ApiError::forbidden());
        }
        for part in ["using", "check"] {
            check_policy_filter(part, body.get(part).unwrap_or(&Value::Null))?;
        }
        let draft = RowPolicyDraft {
            role: text(body, "role", current.map(|p| p.role_id.as_str())),
            collection: text(body, "collection", current.map(|p| p.collection.as_str())),
            privilege: check_privilege(&text(
                body,
                "privilege",
                current.map(|p| p.privilege.as_str()),
            ))?
            .to_string(),
            name: text(body, "name", current.map(|p| p.name.as_str())),
            using: expr(body, "using", current.and_then(|p| p.using_expr.as_ref())),
            check: expr(body, "check", current.and_then(|p| p.check_expr.as_ref())),
        };
        draft.checked(snap, current.map(|p| p.name.as_str()))
    }

    /// The draft with the id of its role, a collection that exists and a name that fits. The name `stored` is not checked again: it
    /// can be older than the limit (issue #1953).
    fn checked(mut self, snap: &Snapshot, stored: Option<&str>) -> ApiResult<RowPolicyDraft> {
        self.role = holder_id(snap, &self.role)?;
        if snap.collection(&self.collection).is_none() {
            return Err(ApiError::invalid_payload(format!(
                "There is no collection called \"{}\".",
                told(&self.collection)
            )));
        }
        if stored != Some(self.name.as_str()) {
            let needed = ApiError::invalid_payload("A row policy needs a name.");
            self.name = check_access_name(&self.name, needed)?;
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::test_snapshot;
    use serde_json::json;

    /// The field a refusal names, "" for a draft or a refusal without one.
    fn refused_field(draft: ApiResult<RowPolicyDraft>) -> String {
        match draft {
            Err(ApiError::Invalid(errors)) => errors[0].field.clone(),
            _ => String::new(),
        }
    }

    #[test]
    fn new_drafts_are_checked() {
        let s = test_snapshot();
        let body = json!({"role": "author", "collection": "articles", "privilege": "select", "name": " own ", "using": {}});
        let d = RowPolicyDraft::from_body(&s, None, &body);
        assert_eq!(d.as_ref().map(|d| d.name.as_str()).ok(), Some("own"));
        assert_eq!(d.map(|d| d.using).ok(), Some(None));
        assert!(RowPolicyDraft::from_body(&s, Some(99), &json!({})).is_err());
        let nameless = json!({"role": "author", "collection": "articles", "privilege": "select"});
        assert!(RowPolicyDraft::from_body(&s, None, &nameless).is_err());
        let bad_privilege =
            json!({"role": "author", "collection": "articles", "privilege": "x", "name": "n"});
        assert!(RowPolicyDraft::from_body(&s, None, &bad_privilege).is_err());
        // As long a name as the label of a collection (issue #1953).
        let named = |length: usize| {
            let mut body = body.clone();
            body["name"] = json!("é".repeat(length));
            RowPolicyDraft::from_body(&s, None, &body)
        };
        assert!(named(100).is_ok());
        assert_eq!(refused_field(named(101)), "name");
        // As many conditions as the filter of a query, in each part (issue #1861).
        for part in ["using", "check"] {
            let many = |n: usize| {
                let mut body = body.clone();
                body[part] = json!({"_or": vec![json!({"title": {"_eq": "a"}}); n]});
                RowPolicyDraft::from_body(&s, None, &body)
            };
            assert!(many(200).is_ok());
            let refused = many(201).err();
            assert_eq!(refused.as_ref().map(ApiError::code), Some("INVALID_BODY"));
            let said = refused.map(|e| e.to_string()).unwrap_or_default();
            assert!(
                said.starts_with(&format!("\"{part}\" of a row policy")),
                "{said}"
            );
        }
    }

    #[test]
    fn changes_merge_over_the_current_policy() {
        let mut s = test_snapshot();
        s.row_policies.push(RowPolicy {
            id: 4,
            role_id: "author".into(),
            collection: "articles".into(),
            privilege: "update".into(),
            name: "own".into(),
            using_expr: Some(json!({"title": {"_eq": "a"}})),
            check_expr: None,
        });
        let d = RowPolicyDraft::from_body(&s, Some(4), &json!({"check": {"title": {"_eq": "b"}}}));
        let d = d.ok();
        assert_eq!(d.as_ref().map(|d| d.privilege.as_str()), Some("update"));
        assert_eq!(
            d.as_ref().and_then(|d| d.using.clone()),
            Some(json!({"title": {"_eq": "a"}}))
        );
        assert_eq!(
            d.and_then(|d| d.check),
            Some(json!({"title": {"_eq": "b"}}))
        );
        // A name stored before names had a limit stays, sent along or not; a new one has to fit (issue #1953).
        let old = "o".repeat(150);
        s.row_policies[0].name = old.clone();
        for body in [json!({}), json!({"name": old})] {
            let kept = RowPolicyDraft::from_body(&s, Some(4), &body);
            assert_eq!(kept.map(|d| d.name).ok(), Some(old.clone()));
        }
        let change = |name: String| RowPolicyDraft::from_body(&s, Some(4), &json!({"name": name}));
        assert_eq!(refused_field(change("n".repeat(101))), "name");
        assert!(change("n".repeat(100)).is_ok());
    }
}
