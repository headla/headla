//! The body of a rename (`POST /collections/{collection}/rename`, `POST /fields/{collection}/{field}/rename`) and its answer.

use headla_core::model::rename::{Impact, MOST_ALIAS_DAYS};
use headla_core::{ApiError, ApiResult};
use headla_wire::model as wire;
use serde_json::Value;

/// `{"to": "new_key", "alias_days": 30}`: the key it gets and the days the old key keeps working (none: it stops at once).
pub fn rename_request(b: &Value) -> ApiResult<(String, u32)> {
    let to = b
        .get("to")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ApiError::field("to", "\"to\" is the new key, as text."))?;
    let days = match b.get("alias_days") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .and_then(|d| u32::try_from(d).ok())
            .filter(|d| *d <= MOST_ALIAS_DAYS)
            .ok_or_else(|| {
                ApiError::field(
                    "alias_days",
                    format!("\"alias_days\" is a whole number from 0 to {MOST_ALIAS_DAYS}."),
                )
            })?,
    };
    Ok((to, days))
}

/// What the rename touches, with the new collection or field when it was made.
pub fn rename_wire(impact: &Impact, made: Option<wire::RenamedItem>) -> wire::Renamed {
    wire::Renamed {
        impact: wire::Impact {
            relations: impact.relations.clone(),
            grants: impact.grants.clone(),
            column_grants: impact.column_grants.clone(),
            row_policies: impact.row_policies.clone(),
            other: impact.other.clone(),
        },
        made,
    }
}

/// What the rename touches, as JSON.
pub fn rename_json(impact: &Impact, made: Option<wire::RenamedItem>) -> Value {
    serde_json::to_value(rename_wire(impact, made)).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_request_names_the_key_and_the_days() {
        assert_eq!(
            rename_request(&json!({"to": "posts"})).ok(),
            Some(("posts".into(), 0))
        );
        let ok = rename_request(&json!({"to": "posts", "alias_days": 365}));
        assert_eq!(ok.ok(), Some(("posts".into(), 365)));
        for bad in [
            json!({}),
            json!({"to": 4}),
            json!({"to": "a", "alias_days": 366}),
            json!({"to": "a", "alias_days": -1}),
            json!({"to": "a", "alias_days": "7"}),
        ] {
            assert!(rename_request(&bad).is_err(), "{bad}");
        }
    }
}
