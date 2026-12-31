//! One problem with one field of a request (`FieldError`) and the reasons it can have (`reason`): what the `errors` of a problem say.

use crate::items::told;

/// Why a field is not valid, as a code a client can match on (the `code` of an entry of `errors` in a problem): the same rule as the
/// codes of problems (`docs/problems.md`).
pub mod reason {
    /// A value is needed and there is none.
    pub const REQUIRED: &str = "REQUIRED";
    /// The value is taken: the field has to be unique.
    pub const DUPLICATE_VALUE: &str = "DUPLICATE_VALUE";
    /// The value is not of the right type, format or set of choices.
    pub const INVALID_VALUE: &str = "INVALID_VALUE";
    /// The property does not apply to the thing it is sent for (a related collection on a field that is not a relation).
    pub const NOT_APPLICABLE: &str = "NOT_APPLICABLE";
    /// Only an administrator may set the value (the number key of a new item).
    pub const ADMINISTRATOR_ONLY: &str = "ADMINISTRATOR_ONLY";
    /// Every reason, as the documentation lists them.
    pub const ALL: [&str; 5] = [
        REQUIRED,
        DUPLICATE_VALUE,
        INVALID_VALUE,
        NOT_APPLICABLE,
        ADMINISTRATOR_ONLY,
    ];
}

/// One problem with one field of a request: which field, what is wrong, and why (a [`reason`] code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: String,
    pub message: String,
    pub code: &'static str,
}

impl FieldError {
    /// A value that is not valid ([`reason::INVALID_VALUE`]).
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> FieldError {
        FieldError::because(field, message, reason::INVALID_VALUE)
    }

    /// A value that is not valid for the reason `code`. The field may be a key the client made up, so it is cut as [`told`] cuts a text.
    pub fn because(
        field: impl Into<String>,
        message: impl Into<String>,
        code: &'static str,
    ) -> FieldError {
        FieldError {
            field: told(&field.into()),
            message: message.into(),
            code,
        }
    }
}
