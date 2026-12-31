//! A refusal that must not show it is one (issue #1377; OWASP ASVS 5.0 V8.2.3): what a caller may not read does not exist for the caller, so
//! the answer is the one for something missing, and only the server log is told the real reason.

use super::{ApiError, ApiResult};

impl ApiError {
    /// Refuse something the caller may not know of: the answer is `shown`, what the caller gets when it does not exist, and
    /// `reason` goes to the log only.
    pub fn unseen<T>(shown: ApiError, reason: impl Into<String>) -> ApiResult<T> {
        Err(ApiError::Unseen {
            shown: Box::new(shown),
            reason: reason.into(),
            gone: false,
        })
    }

    /// Refuse something that is there for nobody (a field that was deleted), in the words of `shown`: `reason` goes to the log only, which
    /// tells it apart from what is hidden from the caller, because no right was refused (issue #1524).
    pub fn gone<T>(shown: ApiError, reason: impl Into<String>) -> ApiResult<T> {
        Err(ApiError::Unseen {
            shown: Box::new(shown),
            reason: reason.into(),
            gone: true,
        })
    }

    /// Was something refused that is there for nobody? For the log, never for an answer.
    pub fn is_gone(&self) -> bool {
        matches!(self, ApiError::Unseen { gone: true, .. })
    }

    /// Why this was really refused, when the answer does not say it. For the log, never for an answer.
    pub fn unseen_reason(&self) -> Option<&str> {
        match self {
            ApiError::Unseen { reason, .. } => Some(reason),
            _ => None,
        }
    }

    /// What the log is told of an error whose message can hold a value, such as the key of a link that was refused (issue #1641): the real reason
    /// of an unseen refusal, the text of an internal error, and otherwise the code with the names of the fields, never the message.
    pub fn for_log(&self) -> String {
        if let ApiError::Internal(why) | ApiError::Unseen { reason: why, .. } = self {
            return why.clone();
        }
        let fields = self.field_errors().into_iter();
        let named: Vec<String> = fields.map(|e| format!("\"{}\"", e.field)).collect();
        if named.is_empty() {
            return self.code().into();
        }
        format!("{} in {}", self.code(), named.join(", "))
    }
}

// The closest test is `statuses_follow_the_kind_of_problem` (`error_tests.rs`), which reads one part of many errors; this one holds every
// part of the answer of one error to that of another.
#[cfg(test)]
#[test]
fn an_unseen_refusal_answers_as_what_it_shows_and_keeps_its_reason_apart() {
    for shown in super::one_of_each() {
        let answer = |e: &ApiError| {
            let kind = (e.status(), e.code(), e.title(), e.wording());
            (kind, e.public_message(), e.field_errors(), e.retry_after())
        };
        let hidden = ApiError::unseen::<()>(shown.clone(), "the real reason").unwrap_err();
        let gone = ApiError::gone::<()>(shown.clone(), "the real reason").unwrap_err();
        assert_eq!((hidden.is_gone(), gone.is_gone()), (false, true));
        for refused in [hidden, gone] {
            assert_eq!(answer(&refused), answer(&shown));
            assert_eq!(refused.unseen_reason(), Some("the real reason"));
        }
    }
    assert_eq!(ApiError::forbidden().unseen_reason(), None);
    assert!(!ApiError::forbidden().is_gone());
}

// The closest test is the one above, which compares whole answers; this one reads what the log gets instead of an answer.
#[cfg(test)]
#[test]
fn the_log_is_told_the_code_and_the_fields_of_a_refusal_and_never_its_message() {
    use super::{no_item_to_link, FieldError};
    let link = FieldError::new("lead", no_item_to_link(987_654, "tags"));
    let two = vec![FieldError::new("a", "x"), FieldError::new("b", "y")];
    for (e, told) in [
        (
            ApiError::UnknownReference(link),
            "UNKNOWN_REFERENCE in \"lead\"",
        ),
        (ApiError::Invalid(two), "VALIDATION_FAILED in \"a\", \"b\""),
        (ApiError::conflict("\"x\" is taken"), "STATE_CONFLICT"),
        (ApiError::internal("the disk is full"), "the disk is full"),
    ] {
        assert_eq!(e.for_log(), told);
    }
    let hidden = ApiError::unseen::<()>(ApiError::Forbidden, "the real reason");
    assert_eq!(hidden.unwrap_err().for_log(), "the real reason");
}
