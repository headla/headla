//! The list of every error code, which the documentation and the tests hold to the naming rule.

/// Every error code, in the order of the variants (the documented problem types). They follow the
/// naming rule of `docs/problems.md` (AIP-193), which `tests/problem_codes.rs` checks; once published
/// a code is only added to.
pub const CODES: [&str; 29] = [
    "PERMISSION_DENIED",
    "INVALID_BODY",
    "INVALID_QUERY_PARAMETER",
    "INVALID_CREDENTIALS",
    "INVALID_TOKEN",
    "TOKEN_EXPIRED",
    "TOO_MANY_ATTEMPTS",
    "TOO_MANY_OPEN_REQUESTS",
    "SECOND_FACTOR_REQUIRED",
    "INVALID_SECOND_FACTOR",
    "SECOND_FACTOR_SETUP_REQUIRED",
    "SETUP_REQUIRED",
    "SETUP_CLOSED",
    "VALIDATION_FAILED",
    "DUPLICATE_VALUE",
    "STATE_CONFLICT",
    "PROPERTY_NOT_APPLICABLE",
    "UNKNOWN_REFERENCE",
    "RESOURCE_NOT_FOUND",
    "UNKNOWN_ROUTE",
    "UNSUPPORTED_METHOD",
    "UNSUPPORTED_CONTENT_TYPE",
    "BODY_TOO_SLOW",
    "BODY_TOO_LARGE",
    "ADDRESS_TOO_LONG",
    "UNSERVABLE_RANGE",
    "TEMPORARILY_UNAVAILABLE",
    "REQUEST_TOOK_TOO_LONG",
    "INTERNAL_ERROR",
];
