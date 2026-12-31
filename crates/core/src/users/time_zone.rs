//! The time zone a person chose (issue #109): a zone of the IANA time zone database, kept by its one name (`Asia/Rangoon` is
//! kept as `Asia/Yangon`), or none (the admin then uses the project's default, else the browser's zone).

use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// The time zone of a request: JSON null or an empty text is none, a zone the selects offer is its one name, anything else is a problem on `field`.
pub fn check_named(v: &Value, field: &str) -> ApiResult<Option<String>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) => crate::time::zones::offered_canonical(s.trim())
            .map(|zone| Some(zone.to_string()))
            .ok_or_else(|| bad(field)),
        _ => Err(bad(field)),
    }
}

/// The problem of a value that names no zone.
fn bad(field: &str) -> ApiError {
    ApiError::field(
        field,
        "A time zone is a name such as \"Europe/Berlin\", or null.",
    )
}

/// The time zone of `PATCH /users/me/preferences` (a problem on `time_zone`).
pub fn check(v: &Value) -> ApiResult<Option<String>> {
    check_named(v, "time_zone")
}

#[cfg(test)]
mod tests {
    // New: the closest, `a_request_names_a_language_none_or_a_problem_on_the_field` in `language.rs`, checks a language tag, a
    // rule of its own module.
    use super::*;
    use serde_json::json;

    #[test]
    fn a_request_names_a_zone_by_its_one_name_none_or_a_problem_on_the_field() {
        assert_eq!(
            check(&json!("Europe/Berlin")).unwrap(),
            Some("Europe/Berlin".to_string())
        );
        assert_eq!(
            check(&json!(" Asia/Rangoon ")).unwrap(),
            Some("Asia/Yangon".to_string())
        );
        assert_eq!(check(&json!(null)).unwrap(), None);
        assert_eq!(check(&json!("")).unwrap(), None);
        for bad in [
            json!(4),
            json!(["UTC"]),
            json!("<script>"),
            json!("Mars/Base"),
            json!("x".repeat(200)),
            // Valid zones the selects do not offer, and a link to one of them: a saved value must be a choice of the select.
            json!("Etc/GMT-14"),
            json!("CST6CDT"),
            json!("GMT"),
        ] {
            let e = check(&bad).unwrap_err();
            let fields: Vec<String> = e.field_errors().into_iter().map(|f| f.field).collect();
            assert_eq!(fields, ["time_zone"], "{bad}");
        }
        let other = check_named(&json!("Nowhere"), "default_time_zone").unwrap_err();
        assert_eq!(other.field_errors()[0].field, "default_time_zone");
    }
}
