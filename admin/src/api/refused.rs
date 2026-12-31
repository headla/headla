//! A refused request as the admin reads it: the `code` of the problem, the message to show and, for a validation problem, what is wrong with
//! each field and why (the `field`, `code` and `message` of each entry of `errors`). A caller that only shows a message uses the message;
//! a form uses the fields to say it at the field.

use headla_wire::problem::Problem;

/// What is wrong with one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldProblem {
    /// The key of the field.
    pub field: String,
    /// Why: `REQUIRED`, `DUPLICATE_VALUE` or `INVALID_VALUE` (the last when the answer gives no reason).
    pub reason: String,
    /// The sentence of the server.
    pub message: String,
}

/// A refused request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Refused {
    /// The status of the answer; 0 when no answer was read (the network, a session that ended).
    pub status: u16,
    pub code: String,
    pub message: String,
    pub fields: Vec<FieldProblem>,
}

impl Refused {
    /// A failure that belongs to no field (the network, a session that ended, an answer that could not be read).
    pub fn plain(message: impl Into<String>) -> Refused {
        Refused {
            message: message.into(),
            ..Refused::default()
        }
    }

    /// The problem `p`, whose `code` and message are already worked out.
    pub fn of(code: String, message: String, p: &Problem) -> Refused {
        let fields = p
            .errors
            .iter()
            .filter_map(|e| {
                Some(FieldProblem {
                    field: e.field.clone()?,
                    reason: if e.code.is_empty() {
                        "INVALID_VALUE".to_string()
                    } else {
                        e.code.clone()
                    },
                    message: e.message.clone(),
                })
            })
            .collect();
        Refused {
            code,
            message,
            fields,
            ..Refused::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::client::problem_of;
    use serde_json::{json, Value};

    #[test]
    fn each_field_of_a_problem_is_read_with_its_reason() {
        let v = json!({"errors": [
            {"field": "title", "message": "empty", "code": "REQUIRED"},
            {"field": "slug", "message": "taken", "code": "DUPLICATE_VALUE"},
            {"field": "views", "message": "not a number"},
            {"message": "no field"}]});
        let r = Refused::of("VALIDATION_FAILED".into(), "m".into(), &problem_of(&v));
        let got: Vec<(&str, &str)> = r
            .fields
            .iter()
            .map(|f| (f.field.as_str(), f.reason.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("title", "REQUIRED"),
                ("slug", "DUPLICATE_VALUE"),
                ("views", "INVALID_VALUE")
            ]
        );
        assert_eq!(r.fields[1].message, "taken");
    }

    #[test]
    fn a_failure_with_no_field_has_none() {
        assert!(Refused::plain("offline").fields.is_empty());
        assert!(Refused::of(
            String::new(),
            String::new(),
            &problem_of(&json!({"errors": []}))
        )
        .fields
        .is_empty());
        assert!(
            Refused::of(String::new(), String::new(), &problem_of(&Value::Null))
                .fields
                .is_empty()
        );
    }
}
