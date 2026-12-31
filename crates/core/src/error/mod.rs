//! The one error type every layer returns to the API. Each variant has an HTTP
//! status and a stable code that clients can match on.

mod codes;
mod field;
mod said;
mod unseen;
mod wait;
mod wording;

pub use codes::CODES;
pub use field::{reason, FieldError};
pub use said::Said;
pub use wait::UNDONE_BY_ANOTHER;
#[cfg(test)]
pub(crate) use wording::one_of_each;
use wording::{invalid_summary, too_many_message};
pub use wording::{no_item_to_link, Wording};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiError {
    /// Missing collection or item, or no permission (deliberately the same answer).
    #[error("Your role can't do this.")]
    Forbidden,
    /// No permission, with a reason (a column grant or a row policy).
    #[error("{0}")]
    ForbiddenBecause(String),
    /// A refusal whose answer, `shown`, does not say what was refused: `reason` does, for the log. With `gone` it is no right that is missing,
    /// but something that is there for nobody ([`ApiError::unseen`], [`ApiError::gone`]).
    #[error("{shown}")]
    Unseen {
        shown: Box<ApiError>,
        reason: String,
        gone: bool,
    },
    #[error("{0}")]
    InvalidPayload(Said),
    #[error("{0}")]
    InvalidQuery(Said),
    /// The items of an answer, or those it would show in others, are more, or take more memory, than it holds: the same answer as [`ApiError::InvalidQuery`], told apart because
    /// fewer items at once can be read (issue #1565).
    #[error("{0}")]
    TooManyItems(String),
    /// A failed sign-in. One message for every cause (no account, wrong
    /// password, suspended account), so it never tells which accounts exist.
    #[error("Incorrect email or password.")]
    InvalidCredentials,
    /// A bearer or refresh token that is not valid.
    #[error("The token is not valid.")]
    InvalidToken,
    #[error("Token expired.")]
    TokenExpired,
    /// A missing item, or one the caller's row policy hides: the same answer.
    #[error("{0}")]
    NotFound(String),
    /// Too many failed sign-ins; try again after this many seconds.
    #[error("{}", too_many_message(*.0))]
    TooManyAttempts(u64),
    /// The address of the client has too many requests open at once (429, issue #1859).
    #[error("Too many requests from your address are open at once. Try again when some of them have ended.")]
    TooManyOpenRequests,
    /// Two-factor sign-in is on for this account and no code was given.
    #[error("Enter the code from your authenticator app.")]
    OtpRequired,
    /// The authenticator or recovery code is not right.
    #[error("That code is not right.")]
    InvalidOtp,
    /// A role of this person requires two-factor sign-in and it is not set up yet.
    #[error("Set up two-factor sign-in first.")]
    TwoFactorSetupRequired,
    /// First-run setup is not finished: only the setup endpoint answers.
    #[error("Finish the first-run setup first.")]
    SetupRequired,
    /// Setup already ran: a superuser exists.
    #[error("Setup is already done.")]
    SetupClosed,
    #[error("{0}")]
    FailedValidation(String),
    /// Fields whose values are not valid (each with its own message).
    #[error("{}", invalid_summary(.0))]
    Invalid(Vec<FieldError>),
    #[error("{0}")]
    NotUnique(String),
    /// A value of one field is taken (409, with the field and the reason in `errors`).
    #[error("{}", .0.message)]
    Duplicate(FieldError),
    /// The request is fine but does not fit the state of the thing (a running job can't be cancelled).
    #[error("{0}")]
    Conflict(String),
    /// The same refusal, caused by the value of one field of the change (409, with the field in `errors`).
    #[error("{}", .0.message)]
    ConflictAt(FieldError),
    /// A property the thing it is sent for cannot have, such as a related collection on a field that is not a relation (422, with
    /// the property in `errors`).
    #[error("{}", .0.message)]
    NotApplicable(FieldError),
    #[error("{0}")]
    InvalidForeignKey(String),
    /// The same refusal, for the link in one field of the change (400, with the field in `errors`).
    #[error("{}", .0.message)]
    UnknownReference(FieldError),
    #[error("{0}")]
    RouteNotFound(String),
    /// The path exists, but not for this method (the `Allow` header lists the ones it has).
    #[error("{0}")]
    MethodNotAllowed(String),
    /// The request body is not `application/json`.
    #[error("{0}")]
    UnsupportedMediaType(String),
    /// The body of the request stood still, or took as a whole, for longer than the server waits (408, issues #1487 and #1859).
    #[error("The request body arrived too slowly. Send the request again.")]
    BodyTooSlow,
    /// The body of the request is larger than the server takes (413, issue #1591).
    #[error("The request body is too large. Send less in one request.")]
    BodyTooLarge,
    /// The address of the request is longer than the server reads (414, issue #1861).
    #[error("The address of the request is too long. Ask for less in one request.")]
    AddressTooLong,
    /// The `Range` of a request for a file cannot be sent: it is outside the file or asks for more than one part (416, issue #289).
    #[error("{0}")]
    UnservableRange(String),
    #[error("{0}")]
    Unavailable(String),
    /// PostgreSQL ended a query of the request, or its wait for a lock, at the time limit (`HEADLA_QUERY_SECONDS`, issues #1491 and #1583).
    #[error("The request took too long. Try again later, ask for less with a filter, or index the fields it filters and sorts by.")]
    TookTooLong,
    /// Too much costly work waits already (password checks, issue #1492); try again after this many seconds.
    #[error("The server is busy. Try again in a few seconds.")]
    Busy(u64),
    #[error("{0}")]
    Internal(String),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn forbidden() -> Self {
        ApiError::Forbidden
    }
    pub fn invalid_payload(m: impl Into<Said>) -> Self {
        ApiError::InvalidPayload(m.into())
    }
    pub fn invalid_query(m: impl Into<Said>) -> Self {
        ApiError::InvalidQuery(m.into())
    }
    pub fn invalid_credentials() -> Self {
        ApiError::InvalidCredentials
    }
    pub fn invalid_token() -> Self {
        ApiError::InvalidToken
    }
    pub fn not_found(m: impl Into<String>) -> Self {
        ApiError::NotFound(m.into())
    }
    pub fn token_expired() -> Self {
        ApiError::TokenExpired
    }
    pub fn failed_validation(m: impl Into<String>) -> Self {
        ApiError::FailedValidation(m.into())
    }
    pub fn not_unique(m: impl Into<String>) -> Self {
        ApiError::NotUnique(m.into())
    }
    /// The value of `field` is taken.
    pub fn duplicate(field: impl Into<String>, message: impl Into<String>) -> Self {
        ApiError::Duplicate(FieldError::because(field, message, reason::DUPLICATE_VALUE))
    }
    pub fn conflict(m: impl Into<String>) -> Self {
        ApiError::Conflict(m.into())
    }
    pub fn conflict_at(field: impl Into<String>, message: impl Into<String>) -> Self {
        ApiError::ConflictAt(FieldError::new(field, message))
    }
    /// The property `property` does not apply here; `message` says why.
    pub fn not_applicable(property: impl Into<String>, message: impl Into<String>) -> Self {
        ApiError::NotApplicable(FieldError::because(
            property,
            message,
            reason::NOT_APPLICABLE,
        ))
    }
    pub fn internal(m: impl Into<String>) -> Self {
        ApiError::Internal(m.into())
    }
    /// One field is not valid.
    pub fn field(field: impl Into<String>, message: impl Into<String>) -> Self {
        ApiError::Invalid(vec![FieldError::new(field, message)])
    }
    /// One field is not valid, for the reason `code`.
    pub fn field_because(
        field: impl Into<String>,
        message: impl Into<String>,
        code: &'static str,
    ) -> Self {
        ApiError::Invalid(vec![FieldError::because(field, message, code)])
    }

    /// HTTP status of the answer.
    pub fn status(&self) -> u16 {
        match self {
            ApiError::Unseen { shown, .. } => shown.status(),
            ApiError::Forbidden | ApiError::ForbiddenBecause(_) => 403,
            ApiError::InvalidPayload(_)
            | ApiError::InvalidQuery(_)
            | ApiError::TooManyItems(_)
            | ApiError::FailedValidation(_)
            | ApiError::Invalid(_)
            | ApiError::InvalidForeignKey(_)
            | ApiError::UnknownReference(_) => 400,
            ApiError::NotUnique(_)
            | ApiError::Duplicate(_)
            | ApiError::Conflict(_)
            | ApiError::ConflictAt(_) => 409,
            ApiError::NotApplicable(_) => 422,
            ApiError::InvalidCredentials
            | ApiError::InvalidToken
            | ApiError::TokenExpired
            | ApiError::OtpRequired
            | ApiError::InvalidOtp => 401,
            ApiError::TwoFactorSetupRequired => 403,
            ApiError::TooManyAttempts(_) | ApiError::TooManyOpenRequests => 429,
            ApiError::SetupRequired => 403,
            ApiError::SetupClosed => 409,
            ApiError::NotFound(_) | ApiError::RouteNotFound(_) => 404,
            ApiError::MethodNotAllowed(_) => 405,
            ApiError::BodyTooSlow => 408,
            ApiError::BodyTooLarge => 413,
            ApiError::AddressTooLong => 414,
            ApiError::UnsupportedMediaType(_) => 415,
            ApiError::UnservableRange(_) => 416,
            ApiError::Unavailable(_) | ApiError::Busy(_) | ApiError::TookTooLong => 503,
            ApiError::Internal(_) => 500,
        }
    }

    /// Stable error code (`UPPER_SNAKE`) clients can match on.
    pub fn code(&self) -> &'static str {
        match self {
            ApiError::Unseen { shown, .. } => shown.code(),
            ApiError::Forbidden | ApiError::ForbiddenBecause(_) => "PERMISSION_DENIED",
            ApiError::InvalidPayload(_) => "INVALID_BODY",
            ApiError::InvalidQuery(_) | ApiError::TooManyItems(_) => "INVALID_QUERY_PARAMETER",
            ApiError::InvalidCredentials => "INVALID_CREDENTIALS",
            ApiError::InvalidToken => "INVALID_TOKEN",
            ApiError::TokenExpired => "TOKEN_EXPIRED",
            ApiError::TooManyAttempts(_) => "TOO_MANY_ATTEMPTS",
            ApiError::TooManyOpenRequests => "TOO_MANY_OPEN_REQUESTS",
            ApiError::OtpRequired => "SECOND_FACTOR_REQUIRED",
            ApiError::InvalidOtp => "INVALID_SECOND_FACTOR",
            ApiError::TwoFactorSetupRequired => "SECOND_FACTOR_SETUP_REQUIRED",
            ApiError::SetupRequired => "SETUP_REQUIRED",
            ApiError::SetupClosed => "SETUP_CLOSED",
            ApiError::NotFound(_) => "RESOURCE_NOT_FOUND",
            ApiError::FailedValidation(_) | ApiError::Invalid(_) => "VALIDATION_FAILED",
            ApiError::NotUnique(_) | ApiError::Duplicate(_) => "DUPLICATE_VALUE",
            ApiError::Conflict(_) | ApiError::ConflictAt(_) => "STATE_CONFLICT",
            ApiError::NotApplicable(_) => "PROPERTY_NOT_APPLICABLE",
            ApiError::InvalidForeignKey(_) | ApiError::UnknownReference(_) => "UNKNOWN_REFERENCE",
            ApiError::RouteNotFound(_) => "UNKNOWN_ROUTE",
            ApiError::MethodNotAllowed(_) => "UNSUPPORTED_METHOD",
            ApiError::UnsupportedMediaType(_) => "UNSUPPORTED_CONTENT_TYPE",
            ApiError::BodyTooSlow => "BODY_TOO_SLOW",
            ApiError::BodyTooLarge => "BODY_TOO_LARGE",
            ApiError::AddressTooLong => "ADDRESS_TOO_LONG",
            ApiError::UnservableRange(_) => "UNSERVABLE_RANGE",
            ApiError::Unavailable(_) | ApiError::Busy(_) => "TEMPORARILY_UNAVAILABLE",
            ApiError::TookTooLong => "REQUEST_TOOK_TOO_LONG",
            ApiError::Internal(_) => "INTERNAL_ERROR",
        }
    }

    /// The message clients see. Internal details are never sent; they are logged instead.
    pub fn public_message(&self) -> String {
        match self {
            ApiError::Unseen { shown, .. } => shown.public_message(),
            ApiError::Internal(_) => "Internal server error.".to_string(),
            other => other.to_string(),
        }
    }

    /// The fields that are not valid, each with its message (empty for most errors).
    pub fn field_errors(&self) -> Vec<FieldError> {
        match self {
            ApiError::Unseen { shown, .. } => shown.field_errors(),
            ApiError::Invalid(list) => list.clone(),
            ApiError::Duplicate(one)
            | ApiError::ConflictAt(one)
            | ApiError::NotApplicable(one)
            | ApiError::UnknownReference(one) => vec![one.clone()],
            _ => vec![],
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
