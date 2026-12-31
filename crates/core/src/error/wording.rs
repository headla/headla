//! The title of an error, and how its message is made (issue #239): a fixed sentence, which every language of the server has as
//! `problem-<code>-detail`, or one built from names, which stays as the error wrote it. The match has no catch-all arm, so a
//! new variant does not compile until it says which it is, and the i18n tests then hold its message to every language.

use super::ApiError;
#[cfg(test)]
use super::FieldError;

/// How the message of an error is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wording {
    /// The same sentence every time (`problem-<code>-detail`).
    Fixed,
    /// A fixed sentence that counts whole minutes (`problem-<code>-detail-one` or `-other`).
    Minutes(u64),
    /// A message built from names or values; it has no translation.
    #[default]
    Built,
}

/// What is said of a link to the item `key` of `collection`, which is not there or which the caller may not read: the same words for both.
pub fn no_item_to_link(key: impl std::fmt::Display, collection: &str) -> String {
    format!("There is no item {key} in \"{collection}\" to link.")
}

/// What a list of field errors says in one sentence.
pub(super) fn invalid_summary(errors: &[super::FieldError]) -> String {
    match errors {
        [] => "The request is not valid.".to_string(),
        [one] => one.message.clone(),
        many => format!("{} fields are not valid.", many.len()),
    }
}

/// "Too many attempts. Try again in N minutes." (whole minutes, at least one).
pub(super) fn too_many_message(secs: u64) -> String {
    let minutes = secs.div_ceil(60).max(1);
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    format!("Too many attempts. Try again in {minutes} {unit}.")
}

impl ApiError {
    /// A short, fixed name of the kind of problem (the same for every occurrence); `public_message` says what happened this time.
    pub fn title(&self) -> &'static str {
        match self {
            ApiError::Unseen { shown, .. } => shown.title(),
            ApiError::Forbidden | ApiError::ForbiddenBecause(_) => "Permission denied",
            ApiError::InvalidPayload(_) => "Invalid request body",
            ApiError::InvalidQuery(_) | ApiError::TooManyItems(_) => "Invalid query parameter",
            ApiError::InvalidCredentials => "Invalid credentials",
            ApiError::InvalidToken => "Invalid token",
            ApiError::TokenExpired => "Token expired",
            ApiError::TooManyAttempts(_) => "Too many attempts",
            ApiError::TooManyOpenRequests => "Too many open requests",
            ApiError::OtpRequired => "Code required",
            ApiError::InvalidOtp => "Invalid code",
            ApiError::TwoFactorSetupRequired => "Two-factor setup required",
            ApiError::SetupRequired => "Setup required",
            ApiError::SetupClosed => "Setup closed",
            ApiError::NotFound(_) => "Not found",
            ApiError::FailedValidation(_) | ApiError::Invalid(_) => "Validation failed",
            ApiError::NotUnique(_) | ApiError::Duplicate(_) => "Duplicate value",
            ApiError::Conflict(_) | ApiError::ConflictAt(_) => "Conflict",
            ApiError::NotApplicable(_) => "Property not applicable",
            ApiError::InvalidForeignKey(_) | ApiError::UnknownReference(_) => "Unknown reference",
            ApiError::RouteNotFound(_) => "Route not found",
            ApiError::MethodNotAllowed(_) => "Method not allowed",
            ApiError::UnsupportedMediaType(_) => "Unsupported media type",
            ApiError::BodyTooSlow => "Request body too slow",
            ApiError::BodyTooLarge => "Request body too large",
            ApiError::AddressTooLong => "Request address too long",
            ApiError::UnservableRange(_) => "Range cannot be sent",
            ApiError::Unavailable(_) | ApiError::Busy(_) => "Service unavailable",
            ApiError::TookTooLong => "Request took too long",
            ApiError::Internal(_) => "Internal server error",
        }
    }

    /// How the message of this error is made.
    pub fn wording(&self) -> Wording {
        use ApiError as E;
        match self {
            E::Forbidden
            | E::InvalidCredentials
            | E::InvalidToken
            | E::TokenExpired
            | E::OtpRequired
            | E::InvalidOtp
            | E::TwoFactorSetupRequired
            | E::SetupRequired
            | E::SetupClosed
            | E::TooManyOpenRequests
            | E::TookTooLong
            | E::Busy(_)
            | E::BodyTooSlow
            | E::BodyTooLarge
            | E::AddressTooLong
            | E::Internal(_) => Wording::Fixed,
            E::TooManyAttempts(secs) => Wording::Minutes(secs.div_ceil(60).max(1)),
            E::Unseen { shown, .. } => shown.wording(),
            E::ForbiddenBecause(_)
            | E::InvalidPayload(_)
            | E::InvalidQuery(_)
            | E::TooManyItems(_)
            | E::NotFound(_)
            | E::FailedValidation(_)
            | E::Invalid(_)
            | E::NotUnique(_)
            | E::Duplicate(_)
            | E::Conflict(_)
            | E::ConflictAt(_)
            | E::NotApplicable(_)
            | E::InvalidForeignKey(_)
            | E::UnknownReference(_)
            | E::RouteNotFound(_)
            | E::MethodNotAllowed(_)
            | E::UnsupportedMediaType(_)
            | E::UnservableRange(_)
            | E::Unavailable(_) => Wording::Built,
        }
    }
}

/// One error of every variant, for the tests of codes, titles and translated messages.
#[cfg(test)]
pub(crate) fn one_of_each() -> Vec<ApiError> {
    use ApiError as E;
    vec![
        E::Forbidden,
        E::ForbiddenBecause("column".into()),
        E::Unseen {
            shown: Box::new(E::InvalidQuery("q".into())),
            reason: "column".into(),
            gone: false,
        },
        E::InvalidPayload("p".into()),
        E::InvalidQuery("q".into()),
        E::TooManyItems("m".into()),
        E::InvalidCredentials,
        E::InvalidToken,
        E::TokenExpired,
        E::NotFound("n".into()),
        E::TooManyAttempts(61),
        E::TooManyOpenRequests,
        E::OtpRequired,
        E::InvalidOtp,
        E::TwoFactorSetupRequired,
        E::SetupRequired,
        E::SetupClosed,
        E::FailedValidation("v".into()),
        E::field("title", "can't be empty"),
        E::NotUnique("u".into()),
        E::duplicate("slug", "taken"),
        E::Conflict("c".into()),
        E::conflict_at("status", "running"),
        E::not_applicable("foreign_key_table", "only for a relation"),
        E::InvalidForeignKey("f".into()),
        E::UnknownReference(FieldError::new("author", "no such item")),
        E::RouteNotFound("r".into()),
        E::MethodNotAllowed("m".into()),
        E::UnsupportedMediaType("t".into()),
        E::BodyTooSlow,
        E::BodyTooLarge,
        E::AddressTooLong,
        E::UnservableRange("r".into()),
        E::Unavailable("a".into()),
        E::TookTooLong,
        E::Busy(10),
        E::Internal("i".into()),
    ]
}
