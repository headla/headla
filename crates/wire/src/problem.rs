//! The shape of an error answer: an RFC 9457 problem (`application/problem+json`). The server builds it
//! (`crates/api/src/http/problem.rs`) and the admin reads it, so a change of a member shows in the compiler of both sides.
//! Reading is lenient: a proxy or an old server may leave members out, and a missing member is empty.

use serde::Serialize;

/// What is wrong with one field of a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FieldProblem {
    /// The key of the field; none when the problem belongs to no field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The sentence to show.
    pub message: String,
    /// Why: `REQUIRED`, `DUPLICATE_VALUE`, `INVALID_VALUE`, … (empty when the answer gives no reason).
    pub code: String,
}

crate::json_read!(FieldProblem {
    field,
    message: default,
    code: default
});

/// An error answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Problem {
    /// The address that names the kind of problem (left out by a proxy that answers on its own).
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub title: String,
    pub status: u16,
    /// The public message.
    pub detail: String,
    /// The machine-readable code, such as `PERMISSION_DENIED`.
    pub code: String,
    /// What is wrong with each field, when a request is not valid.
    pub errors: Vec<FieldProblem>,
    /// The path of the request that failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// For a server error: the request's reference, which is also in the log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

crate::json_read!(Problem {
    kind: "type",
    title: default,
    status: default,
    detail: default,
    code: default,
    errors: default,
    instance: default,
    reference: default
});

/// The text at `key`, or none when there is no text there.
fn text_at(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|m| m.as_str()).map(String::from)
}

impl FieldProblem {
    /// Read one entry member by member: a member of the wrong type is left empty and the others are kept.
    fn read_leniently(v: &serde_json::Value) -> FieldProblem {
        FieldProblem {
            field: text_at(v, "field"),
            message: text_at(v, "message").unwrap_or_default(),
            code: text_at(v, "code").unwrap_or_default(),
        }
    }
}

impl Problem {
    /// Read an answer member by member (a proxy or an old server may send a wrong type, or `null`, for one): that member is empty
    /// and the others are kept, so one bad member does not lose the `code`, the `detail` and the field errors. A `status` may also be
    /// a number written as text. A value that is not an object is an empty problem.
    pub fn read_leniently(v: &serde_json::Value) -> Problem {
        let status = match v.get("status") {
            Some(serde_json::Value::Number(n)) => n.as_u64(),
            Some(serde_json::Value::String(s)) => s.trim().parse().ok(),
            _ => None,
        };
        Problem {
            kind: text_at(v, "type"),
            title: text_at(v, "title").unwrap_or_default(),
            status: status.and_then(|n| u16::try_from(n).ok()).unwrap_or(0),
            detail: text_at(v, "detail").unwrap_or_default(),
            code: text_at(v, "code").unwrap_or_default(),
            errors: v
                .get("errors")
                .and_then(|e| e.as_array())
                .map(|list| list.iter().map(FieldProblem::read_leniently).collect())
                .unwrap_or_default(),
            instance: text_at(v, "instance"),
            reference: text_at(v, "reference"),
        }
    }

    /// The message to show a person: the field messages when several fields are wrong, else the `detail`, then the `title`.
    /// None when the answer has neither.
    pub fn message(&self) -> Option<String> {
        if self.errors.len() > 1 {
            let all: Vec<&str> = self.errors.iter().map(|e| e.message.as_str()).collect();
            return Some(all.join(" "));
        }
        [&self.detail, &self.title]
            .into_iter()
            .find(|s| !s.is_empty())
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::round_trip;

    #[test]
    fn a_problem_is_read_and_written_as_the_server_wrote_it() {
        let p: Problem = round_trip(
            r#"{"type":"https://headla.com/problems/duplicate-value","title":"Duplicate value","status":409,"detail":"The slug is taken.","code":"DUPLICATE_VALUE","errors":[{"field":"slug","message":"taken","code":"DUPLICATE_VALUE"}],"instance":"/items/a","reference":"r1"}"#,
        );
        assert_eq!(
            (p.status, p.errors[0].field.as_deref()),
            (409, Some("slug"))
        );
    }

    #[test]
    fn members_that_are_left_out_read_as_empty() {
        let p: Problem = serde_json::from_str(r#"{"title":"Token expired"}"#).unwrap();
        assert_eq!(p.message().as_deref(), Some("Token expired"));
        assert_eq!((p.code.as_str(), p.errors.len()), ("", 0));
        assert_eq!(Problem::default().message(), None);
    }

    #[test]
    fn several_field_messages_are_joined_and_one_gives_way_to_the_detail() {
        let two = r#"{"detail":"2 fields.","errors":[{"field":"a","message":"A is empty."},{"message":"B is taken."}]}"#;
        let p: Problem = serde_json::from_str(two).unwrap();
        assert_eq!(p.message().as_deref(), Some("A is empty. B is taken."));
        assert_eq!(p.errors[1].field, None);
        let one: Problem =
            serde_json::from_str(r#"{"detail":"Bad.","errors":[{"message":"A is empty."}]}"#)
                .unwrap();
        assert_eq!(one.message().as_deref(), Some("Bad."));
    }

    // Closest test: `members_that_are_left_out_read_as_empty`, which leaves members out; this gives members of the wrong type.
    #[test]
    fn one_member_of_the_wrong_type_does_not_lose_the_others() {
        let p = Problem::read_leniently(&serde_json::json!({
            "detail": null, "title": "Forbidden", "status": "403", "code": "PERMISSION_DENIED",
            "errors": [{"field": "a", "message": null, "code": "REQUIRED"}]
        }));
        assert_eq!(
            (p.status, p.code.as_str(), p.message().as_deref()),
            (403, "PERMISSION_DENIED", Some("Forbidden"))
        );
        assert_eq!(
            (
                p.errors.len(),
                p.errors[0].field.as_deref(),
                p.errors[0].code.as_str()
            ),
            (1, Some("a"), "REQUIRED")
        );
        assert_eq!(
            Problem::read_leniently(&serde_json::json!("x")),
            Problem::default()
        );
    }
}
