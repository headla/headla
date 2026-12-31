//! The one mapping from an `ApiError` to an RFC 9457 problem details document
//! (`application/problem+json`): `type`, `title`, `status`, `detail`, `instance`,
//! plus the extension members `code`, `errors`, (server errors only) `reference` and any of one answer's own. Internal details (SQL, stack
//! traces, names inside the server) never appear: `detail` is the error's public
//! message and everything else is logged.

use headla_core::{ApiError, FieldError};
use serde_json::Value;

/// Every problem type is an address under this one.
pub const TYPE_BASE: &str = "https://headla.com/problems/";

/// The media type of an error answer.
pub const CONTENT_TYPE: &str = "application/problem+json";

/// An error answer as data (kept on the response so the middleware can add the
/// request path as `instance`).
#[derive(Clone, PartialEq)]
pub struct Problem {
    pub status: u16,
    pub code: &'static str,
    pub title: &'static str,
    pub detail: String,
    pub errors: Vec<FieldError>,
    /// For a server error: the request's reference, which is also in the log.
    pub reference: Option<String>,
    /// Further extension members of this one answer (RFC 9457, section 3.2), such as the caller's renewed `session` (#748).
    pub members: serde_json::Map<String, Value>,
    /// The error the answer was made from, kept to write its title and message in the reader's language (issue #239).
    pub source: Option<ApiError>,
}

impl std::fmt::Debug for Problem {
    /// The extension members are left out: they may hold tokens (#748) that `{:?}` in a log line must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Problem")
            .field("status", &self.status)
            .field("code", &self.code)
            .field("title", &self.title)
            .field("detail", &self.detail)
            .field("errors", &self.errors)
            .field("reference", &self.reference)
            .finish_non_exhaustive()
    }
}

/// The problem of a request that a browser is not shown, because it is sent on to a page instead (a refused sign-in with a
/// provider), or of a refused token at an address that answers everybody (`/server/info`, issue #1374): kept on the response so the
/// refusal is still the security event it would be (issue #1173).
#[derive(Debug, Clone, PartialEq)]
pub struct Unsent(pub Problem);

/// `DUPLICATE_VALUE` as `duplicate-value`.
pub fn slug(code: &str) -> String {
    code.to_ascii_lowercase().replace('_', "-")
}

/// The address that identifies the kind of problem.
pub fn type_uri(code: &str) -> String {
    format!("{TYPE_BASE}{}", slug(code))
}

impl Problem {
    pub fn of(e: &ApiError) -> Problem {
        Problem {
            status: e.status(),
            code: e.code(),
            title: e.title(),
            detail: e.public_message(),
            errors: e.field_errors(),
            reference: None,
            members: serde_json::Map::new(),
            source: Some(e.clone()),
        }
    }

    /// Write the title and the fixed message in language `tag` (a message built from names stays English); English, or a
    /// problem not made from an error, is left as it is.
    pub fn localize(&mut self, tag: &str) {
        if let Some(e) = self
            .source
            .as_ref()
            .filter(|_| tag != headla_core::i18n::ENGLISH)
        {
            self.title = headla_core::i18n::problems::title(tag, self.code);
            self.detail = headla_core::i18n::problems::detail(tag, e);
        }
    }

    /// The answer as the shape of `headla-wire` (the shape the admin reads); `instance` is the path of the request that failed.
    pub fn to_wire(&self, instance: Option<&str>) -> headla_wire::problem::Problem {
        headla_wire::problem::Problem {
            kind: Some(type_uri(self.code)),
            title: self.title.to_string(),
            status: self.status,
            detail: self.detail.clone(),
            code: self.code.to_string(),
            errors: self
                .errors
                .iter()
                .map(|e| headla_wire::problem::FieldProblem {
                    field: Some(e.field.clone()),
                    message: e.message.clone(),
                    code: e.code.to_string(),
                })
                .collect(),
            instance: instance.map(str::to_string),
            reference: self.reference.clone(),
        }
    }

    /// The JSON document; `instance` is the path of the request that failed.
    pub fn to_value(&self, instance: Option<&str>) -> Value {
        let mut out = serde_json::to_value(self.to_wire(instance)).unwrap_or(Value::Null);
        // A member never replaces a standard one.
        for (name, value) in &self.members {
            if out.get(name).is_none() {
                out[name.as_str()] = value.clone();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_field_error_carries_its_field_its_message_and_its_reason() {
        let found = Problem::of(&ApiError::field_because("title", "is needed", "REQUIRED"))
            .to_value(Some("/items/a"));
        assert_eq!(
            found["errors"],
            json!([{"field": "title", "message": "is needed", "code": "REQUIRED"}])
        );
        let taken = Problem::of(&ApiError::duplicate("slug", "taken")).to_value(None);
        assert_eq!(
            (taken["status"].clone(), taken["code"].clone()),
            (json!(409), json!("DUPLICATE_VALUE"))
        );
        assert_eq!(taken["errors"][0]["code"], "DUPLICATE_VALUE");
    }

    #[test]
    fn types_are_kebab_case_addresses_of_the_code() {
        assert_eq!(slug("DUPLICATE_VALUE"), "duplicate-value");
        assert_eq!(slug("PERMISSION_DENIED"), "permission-denied");
        assert_eq!(
            type_uri("TOKEN_EXPIRED"),
            "https://headla.com/problems/token-expired"
        );
    }

    #[test]
    fn a_problem_has_every_rfc_member_and_the_extensions() {
        let v = Problem::of(&ApiError::not_unique("The slug is taken."))
            .to_value(Some("/items/articles"));
        assert_eq!(v["type"], "https://headla.com/problems/duplicate-value");
        assert_eq!(v["title"], "Duplicate value");
        assert_eq!(v["status"], 409);
        assert_eq!(v["detail"], "The slug is taken.");
        assert_eq!(v["instance"], "/items/articles");
        assert_eq!(v["code"], "DUPLICATE_VALUE");
        assert_eq!(v["errors"], json!([]));
        // The admin reads the same document as the shape of `headla-wire`.
        let read: headla_wire::problem::Problem = serde_json::from_value(v).unwrap();
        assert_eq!(
            (read.status, read.instance.as_deref()),
            (409, Some("/items/articles"))
        );
    }

    #[test]
    fn field_errors_are_listed_with_field_and_message() {
        let e = ApiError::field("title", "Value for field \"title\" can't be empty.");
        let v = Problem::of(&e).to_value(None);
        assert_eq!(v["errors"][0]["field"], "title");
        assert!(v["errors"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("empty")));
        assert!(v.get("instance").is_none(), "no path known yet");
        assert_eq!(v["status"], 400);
        assert_eq!(v["code"], "VALIDATION_FAILED");
    }

    #[test]
    fn internal_errors_say_nothing_about_the_inside() {
        let v = Problem::of(&ApiError::internal(
            "SELECT * FROM headla_users failed at 10.0.0.3",
        ))
        .to_value(Some("/x"));
        let text = v.to_string();
        for secret in ["SELECT", "headla_users", "10.0.0.3"] {
            assert!(!text.contains(secret), "{secret} leaked: {text}");
        }
        assert_eq!(v["status"], 500);
        assert_eq!(v["detail"], "Internal server error.");
    }

    /// Issue #748. Closest test: `internal_errors_say_nothing_about_the_inside`, which checks the JSON document; `{:?}` is a
    /// different writer (log lines and panic messages), so it gets its own case.
    #[test]
    fn debug_names_the_problem_and_leaves_its_members_out() {
        let mut p = Problem::of(&ApiError::field("title", "is needed"));
        p.members.insert(
            "session".into(),
            json!({"access_token": "secret-token-748"}),
        );
        let text = format!("{p:?}");
        for shown in [
            "Problem",
            "status: 400",
            "\"VALIDATION_FAILED\"",
            "title: \"",
            "\"is needed\"",
        ] {
            assert!(text.contains(shown), "{shown} is missing: {text}");
        }
        assert!(text.contains(&format!("{:?}", p.title)), "{text}");
        for hidden in ["secret-token-748", "session", "members"] {
            assert!(!text.contains(hidden), "{hidden} leaked: {text}");
        }
    }

    #[test]
    fn every_error_code_has_a_type_documented_in_the_problem_list() {
        let docs = include_str!("../../../../docs/problems.md");
        for code in headla_core::CODES {
            assert!(
                docs.contains(&type_uri(code)),
                "docs/problems.md does not describe {code}"
            );
            assert!(
                docs.contains(code),
                "docs/problems.md does not mention {code}"
            );
        }
    }
}

#[cfg(test)]
mod rfc9457_tests;
