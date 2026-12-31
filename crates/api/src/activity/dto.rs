//! The activity DTOs: an entry as the API shows it is the wire shape of `headla-wire`.

use headla_core::Activity;
use headla_wire::activity::Entry;
use serde_json::Value;

/// The filters of `GET /activity` as the OpenAPI document describes them. Only a description: the handler reads them.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ActivityQueryParams {
    /// Only the changes of this collection.
    pub collection: Option<String>,
    /// With `collection`: only the changes of this item, by its key.
    pub item: Option<String>,
    /// Only the changes of this kind.
    #[param(inline)]
    pub action: Option<ActivityAction>,
    /// Only the changes made by this person, by their id.
    pub user: Option<String>,
    /// Only the changes on or after this day (`YYYY-MM-DD`).
    #[param(format = Date)]
    pub from: Option<String>,
    /// Only the changes on or before this day (`YYYY-MM-DD`).
    #[param(format = Date)]
    pub to: Option<String>,
    /// The time zone `from` and `to` are days of, by its IANA name (`Europe/Berlin`); UTC when not given. A name that is no zone is a 400.
    pub zone: Option<String>,
    /// Only the changes of this role: the role, its grants and its row policies.
    pub role: Option<String>,
}

/// One of the actions the activity log records ([`headla_core::ACTIONS`]).
#[derive(Debug)]
pub struct ActivityAction;

impl utoipa::PartialSchema for ActivityAction {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        crate::http::openapi::words(&headla_core::ACTIONS, "A kind of change")
    }
}

impl utoipa::ToSchema for ActivityAction {}

/// The fields an entry records, when they are an object (they always are).
fn fields(v: &Option<Value>) -> Option<headla_wire::activity::Fields> {
    match v {
        Some(Value::Object(m)) => Some(m.clone()),
        _ => None,
    }
}

/// One entry of the activity list as the API shows it.
pub fn entry_wire(a: &Activity) -> Entry {
    Entry {
        id: a.id,
        action: a.action.clone(),
        user: a.user.clone(),
        timestamp: a.timestamp.clone(),
        collection: a.collection.clone(),
        item: a.item.clone(),
        ip_address: a.ip_address.clone(),
        user_agent: a.user_agent.clone(),
        request_id: a.request_id.clone(),
        before: fields(&a.before),
        after: fields(&a.after),
    }
}

/// `GET /activity`: the entries.
pub fn activity_json(list: &[Activity]) -> Value {
    let entries: Vec<Entry> = list.iter().map(entry_wire).collect();
    serde_json::to_value(entries).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_entry_is_shown_as_it_was_before_the_wire_shape() {
        let a = Activity {
            id: 5,
            action: "update".into(),
            user: Some("u".into()),
            timestamp: "2026-11-26T10:00:00+00:00".into(),
            collection: "articles".into(),
            item: "7".into(),
            ip_address: None,
            user_agent: None,
            request_id: Some("r".into()),
            before: Some(json!({"title": "A"})),
            after: None,
        };
        assert_eq!(
            serde_json::to_value(&a).ok(),
            Some(activity_json(std::slice::from_ref(&a))[0].clone())
        );
    }
}
