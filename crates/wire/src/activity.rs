//! The shape of `/activity`: one entry of the activity list.

use serde::Serialize;
use serde_json::{Map, Value};

/// The fields an entry records before or after a change: the key of a field of the collection and its value (the fields are the
/// project's own, so the keys are not known here).
pub type Fields = Map<String, Value>;

/// One entry of the activity list, as `GET /activity` shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Entry {
    pub id: i64,
    /// `create`, `update`, `login_failed`, …
    pub action: String,
    /// The person (their id, or `token:…` for an API token); none for Headla's own work and for a sign-in that failed.
    pub user: Option<String>,
    pub timestamp: String,
    pub collection: String,
    pub item: String,
    /// Client address of the change; none for Headla's own work.
    pub ip_address: Option<String>,
    /// The client (`User-Agent`) of the change; none for Headla's own work and for entries made before it was recorded.
    pub user_agent: Option<String>,
    /// The request that made the change (`x-request-id`).
    pub request_id: Option<String>,
    /// The changed fields before the change (a create has none). A decimal is a text, as in the item.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub before: Option<Fields>,
    /// The same fields after the change (a delete has none). A decimal is a text, as in the item.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub after: Option<Fields>,
}

impl Entry {
    /// The address a failed sign-in was tried with (the entry has no person; its `after` holds the address).
    pub fn attempted_email(&self) -> Option<&str> {
        self.after.as_ref()?.get("email")?.as_str()
    }

    /// Was it made with an API token (`token:…`)?
    pub fn by_token(&self) -> bool {
        self.user
            .as_deref()
            .is_some_and(|u| u.starts_with("token:"))
    }
}

crate::json_read!(Entry {
    id,
    action,
    user,
    timestamp,
    collection,
    item,
    ip_address: default,
    user_agent: default,
    request_id: default,
    before: default,
    after: default
});
#[cfg(test)]
mod tests {
    use super::*;

    /// What the server answered for an update, recorded.
    const UPDATE: &str = r#"{"id":812,"action":"update","user":"3f2a","timestamp":"2026-11-26T10:00:00.123456+00:00","collection":"articles","item":"7","ip_address":"203.0.113.7","user_agent":"Mozilla/5.0 (X11; Linux x86_64) Firefox/133.0","request_id":"7b1c","before":{"title":"A"},"after":{"title":"B"}}"#;
    /// A sign-in that failed: no person, the address in `after`.
    const FAILED: &str = r#"{"id":813,"action":"login_failed","user":null,"timestamp":"2026-11-26T10:01:00+00:00","collection":"headla_users","item":"-","ip_address":null,"user_agent":null,"request_id":null,"before":null,"after":{"email":"who@example.org"}}"#;

    fn round_trip(recorded: &str) -> Entry {
        let entry: Entry = serde_json::from_str(recorded).unwrap();
        assert_eq!(
            serde_json::to_string(&entry).unwrap(),
            recorded,
            "the shape writes what the server wrote"
        );
        entry
    }

    #[test]
    fn an_entry_is_read_and_written_as_the_server_wrote_it() {
        let e = round_trip(UPDATE);
        assert_eq!(
            (e.id, e.action.as_str(), e.user.as_deref()),
            (812, "update", Some("3f2a"))
        );
        assert_eq!(
            e.before.as_ref().and_then(|b| b.get("title")),
            Some(&Value::from("A"))
        );
        assert!(!e.by_token() && e.attempted_email().is_none());
        assert_eq!(
            e.user_agent.as_deref(),
            Some("Mozilla/5.0 (X11; Linux x86_64) Firefox/133.0")
        );
    }

    #[test]
    fn a_failed_sign_in_has_no_person_and_names_the_address_it_tried() {
        let e = round_trip(FAILED);
        assert!(e.user.is_none() && e.before.is_none());
        assert_eq!(e.attempted_email(), Some("who@example.org"));
    }

    #[test]
    fn an_entry_without_the_optional_parts_is_read() {
        let bare: Entry = serde_json::from_str(
            r#"{"id":1,"action":"login","user":"t","timestamp":"t","collection":"c","item":"i"}"#,
        )
        .unwrap();
        assert!(
            bare.ip_address.is_none()
                && bare.user_agent.is_none()
                && bare.request_id.is_none()
                && bare.before.is_none()
                && bare.after.is_none()
        );
        let token: Entry = serde_json::from_str(r#"{"id":2,"action":"create","user":"token:abc","timestamp":"t","collection":"c","item":"i"}"#).unwrap();
        assert!(token.by_token());
    }
}
