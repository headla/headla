//! Tests of the API error: statuses, codes, messages and titles.

use super::*;

#[test]
fn every_code_is_listed_once_and_in_upper_snake_case() {
    for e in one_of_each() {
        assert!(CODES.contains(&e.code()), "{} is not in CODES", e.code());
    }
    for code in CODES {
        assert!(
            code.chars().all(|c| c.is_ascii_uppercase() || c == '_'),
            "{code}"
        );
        assert!(
            one_of_each().iter().any(|e| e.code() == code),
            "no error has {code}"
        );
    }
}

#[test]
fn statuses_follow_the_kind_of_problem() {
    let status = |e: ApiError| e.status();
    assert_eq!(status(ApiError::not_unique("taken")), 409);
    assert_eq!(status(ApiError::forbidden()), 403);
    assert_eq!(status(ApiError::MethodNotAllowed("m".into())), 405);
    assert_eq!(status(ApiError::UnservableRange("r".into())), 416);
    assert_eq!(status(ApiError::UnsupportedMediaType("t".into())), 415);
    assert_eq!(status(ApiError::BodyTooSlow), 408);
    assert_eq!(status(ApiError::BodyTooLarge), 413);
    assert_eq!(status(ApiError::AddressTooLong), 414);
    assert_eq!(status(ApiError::token_expired()), 401);
    assert_eq!(status(ApiError::invalid_credentials()), 401);
    assert_eq!(status(ApiError::OtpRequired), 401);
    assert_eq!(status(ApiError::InvalidOtp), 401);
    assert_eq!(status(ApiError::TwoFactorSetupRequired), 403);
    assert_eq!(status(ApiError::field("a", "b")), 400);
    assert_eq!(status(ApiError::RouteNotFound("x".into())), 404);
    assert_eq!(status(ApiError::Unavailable("x".into())), 503);
    assert_eq!(status(ApiError::TookTooLong), 503);
    assert_eq!(status(ApiError::internal("x")), 500);
}

#[test]
fn a_sign_in_failure_has_one_message_and_status() {
    let e = ApiError::invalid_credentials();
    assert_eq!(e.public_message(), "Incorrect email or password.");
    assert_eq!((e.status(), e.code()), (401, "INVALID_CREDENTIALS"));
    assert_eq!(ApiError::invalid_token().status(), 401);
}

#[test]
fn too_many_attempts_names_whole_minutes_and_asks_to_wait() {
    let say = |s| ApiError::TooManyAttempts(s).public_message();
    assert_eq!(say(1), "Too many attempts. Try again in 1 minute.");
    assert_eq!(say(60), "Too many attempts. Try again in 1 minute.");
    assert_eq!(say(61), "Too many attempts. Try again in 2 minutes.");
    assert_eq!(ApiError::TooManyAttempts(90).status(), 429);
    assert_eq!(ApiError::TooManyAttempts(90).retry_after(), Some(90));
    let open = ApiError::TooManyOpenRequests;
    assert_eq!((open.status(), open.retry_after()), (429, Some(5)));
    let busy = ApiError::Unavailable("busy".into());
    assert_eq!(busy.retry_after(), Some(5), "a 503 says so too");
    assert_eq!(ApiError::forbidden().retry_after(), None);
    // A busy server asks to wait too (issue #1492), at least a second.
    let busy = ApiError::Busy(10);
    assert_eq!((busy.status(), busy.retry_after()), (503, Some(10)));
    assert_eq!(ApiError::Busy(0).retry_after(), Some(1));
    assert_eq!(
        busy.public_message(),
        "The server is busy. Try again in a few seconds."
    );
    assert_eq!(ApiError::not_found("x").status(), 404);
}

/// The closest test is the one above, about the seconds to wait: some errors that pass name none (issue #1856).
#[test]
fn what_the_database_or_the_server_had_no_time_or_place_for_passes_and_a_refusal_does_not() {
    let named = ["TEMPORARILY_UNAVAILABLE", "REQUEST_TOOK_TOO_LONG"];
    for e in one_of_each() {
        assert_eq!(e.passes(), named.contains(&e.code()), "{e:?}");
    }
    assert!(ApiError::conflict(UNDONE_BY_ANOTHER).passes());
}

#[test]
fn internal_details_never_reach_the_message() {
    let hidden = ApiError::internal("pool exploded at 10.0.0.3");
    assert_eq!(hidden.public_message(), "Internal server error.");
    assert!(!hidden.title().contains("10.0.0.3"));
}

#[test]
fn a_field_error_says_which_field_and_what_is_wrong() {
    let e = ApiError::field("title", "can't be empty");
    assert_eq!(
        e.field_errors(),
        vec![FieldError::new("title", "can't be empty")]
    );
    // The field can be a key the client made up, so it is cut after 64 characters (issue #1705).
    let made_up = FieldError::new("k".repeat(1_000_000), "no such field");
    assert!(made_up.field == format!("{}…", "k".repeat(64)));
    assert_eq!(e.public_message(), "can't be empty");
    // A link to an item that is not there, or that the caller may not read (issue #1445).
    let link = FieldError::new("author", no_item_to_link(7, "authors"));
    let said = "There is no item 7 in \"authors\" to link.";
    let e = ApiError::UnknownReference(link.clone());
    assert_eq!((e.public_message().as_str(), e.status()), (said, 400));
    assert_eq!(e.field_errors(), vec![link]);
    let two = ApiError::Invalid(vec![FieldError::new("a", "x"), FieldError::new("b", "y")]);
    assert_eq!(two.public_message(), "2 fields are not valid.");
    assert_eq!(
        ApiError::Invalid(vec![]).public_message(),
        "The request is not valid."
    );
    assert!(ApiError::forbidden().field_errors().is_empty());
}

#[test]
fn titles_are_fixed_per_kind() {
    assert_eq!(
        ApiError::forbidden().title(),
        ApiError::ForbiddenBecause("x".into()).title()
    );
    assert_eq!(
        ApiError::field("a", "b").title(),
        ApiError::failed_validation("c").title()
    );
}

#[test]
fn a_field_error_says_why_with_a_code_a_client_can_match_on() {
    let plain = ApiError::field("title", "can't be empty");
    assert_eq!(plain.field_errors()[0].code, reason::INVALID_VALUE);
    let missing = ApiError::field_because("title", "is needed", reason::REQUIRED);
    assert_eq!(missing.field_errors()[0].code, "REQUIRED");
    assert_eq!(
        (missing.status(), missing.code()),
        (400, "VALIDATION_FAILED")
    );
    let taken = ApiError::duplicate("slug", "has to be unique");
    assert_eq!(
        taken.field_errors(),
        vec![FieldError::because(
            "slug",
            "has to be unique",
            "DUPLICATE_VALUE"
        )]
    );
    assert_eq!((taken.status(), taken.code()), (409, "DUPLICATE_VALUE"));
    assert_eq!(taken.title(), "Duplicate value");
    assert_eq!(taken.public_message(), "has to be unique");
    // A conflict with the state of the project can name the field of the change it refuses.
    let kept = ApiError::conflict_at("status", "must stay active");
    assert_eq!(
        kept.field_errors(),
        vec![FieldError::new("status", "must stay active")]
    );
    assert_eq!((kept.status(), kept.code()), (409, "STATE_CONFLICT"));
    assert_eq!(kept.title(), ApiError::conflict("x").title());
    assert_eq!(kept.public_message(), "must stay active");
    // A property the thing it is sent for does not have (issue #519) is a 422 that names the property.
    let alien = ApiError::not_applicable("foreign_key_table", "is only for a relation");
    let why = FieldError::because(
        "foreign_key_table",
        "is only for a relation",
        "NOT_APPLICABLE",
    );
    assert_eq!(alien.field_errors(), vec![why]);
    assert_eq!(
        (alien.status(), alien.code()),
        (422, "PROPERTY_NOT_APPLICABLE")
    );
    assert_eq!(alien.title(), "Property not applicable");
    assert_eq!(alien.public_message(), "is only for a relation");
}

#[test]
fn the_reasons_follow_the_naming_rule_of_the_codes() {
    for r in reason::ALL {
        let b = r.as_bytes();
        assert!(b.len() >= 3 && b.len() <= 63, "{r}");
        assert!(b[0].is_ascii_uppercase() && b[b.len() - 1] != b'_', "{r}");
        assert!(
            b.iter()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_'),
            "{r}"
        );
    }
    assert_eq!(reason::ALL.len(), 5);
}
