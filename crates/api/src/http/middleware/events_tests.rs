//! The security event of an answer: which kind it is, and what its line says.

use super::*;
use headla_core::FieldError;

#[test]
fn each_refusal_is_the_event_of_its_status_and_code_and_other_answers_are_none() {
    assert_eq!(kind_of(403, "PERMISSION_DENIED"), Some(Kind::AuthzFail));
    assert_eq!(kind_of(401, "INVALID_TOKEN"), Some(Kind::AuthnTokenInvalid));
    assert_eq!(kind_of(401, "TOKEN_EXPIRED"), Some(Kind::SessionExpired));
    assert_eq!(
        kind_of(400, "VALIDATION_FAILED"),
        Some(Kind::InputValidationFail)
    );
    assert_eq!(
        kind_of(400, "INVALID_BODY"),
        Some(Kind::InputValidationFail)
    );
    assert_eq!(
        kind_of(413, "BODY_TOO_LARGE"),
        Some(Kind::InputValidationFail),
        "a body that is too large (issue #1591)"
    );
    assert_eq!(
        kind_of(414, "ADDRESS_TOO_LONG"),
        Some(Kind::InputValidationFail)
    );
    assert_eq!(
        kind_of(415, "UNSUPPORTED_CONTENT_TYPE"),
        Some(Kind::InputValidationFail)
    );
    assert_eq!(
        kind_of(429, "TOO_MANY_ATTEMPTS"),
        Some(Kind::ExcessRateLimitExceeded)
    );
    assert_eq!(
        kind_of(429, "TOO_MANY_OPEN_REQUESTS"),
        Some(Kind::ExcessRateLimitExceeded)
    );
    assert_eq!(kind_of(403, "SETUP_REQUIRED"), Some(Kind::SequenceFail));
    assert_eq!(kind_of(409, "STATE_CONFLICT"), Some(Kind::BusinessRuleFail));
    assert_eq!(
        kind_of(409, "DUPLICATE_VALUE"),
        Some(Kind::BusinessRuleFail)
    );
    assert_eq!(kind_of(409, "SETUP_CLOSED"), Some(Kind::SequenceFail));
    assert_eq!(
        kind_of(408, "BODY_TOO_SLOW"),
        Some(Kind::SlowClient),
        "a body that stands still (issue #1570)"
    );
    assert_eq!(
        kind_of(401, "INVALID_CREDENTIALS"),
        None,
        "a failed sign-in is in the activity list"
    );
    assert_eq!(kind_of(404, "RESOURCE_NOT_FOUND"), None);
    assert_eq!(kind_of(500, "INTERNAL_ERROR"), None);
    let names: Vec<_> = Kind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(names.len(), 8);
    assert!(names
        .iter()
        .all(|n| n.chars().all(|c| c.is_ascii_lowercase() || c == '_')));
}

// The closest test is the one above, which reads the kind of an answer; headers that do not arrive in time have no answer (issue #1570).
// The line it writes is read in `crates/server/tests/slow_clients.rs`.
#[test]
fn a_connection_whose_headers_do_not_arrive_is_counted_as_a_slow_client() {
    let slow = || {
        let counted = counts();
        let kind = counted.iter().find(|(name, _)| *name == "slow_client");
        kind.map_or(0, |(_, count)| *count)
    };
    let before = slow();
    headers_too_slow("203.0.113.9".parse().unwrap());
    assert!(slow() > before);
}

// The closest test is the first one, which reads a status and a code; it has no answer that could keep a problem.
#[test]
fn a_refused_browser_that_is_sent_on_keeps_its_problem_for_the_event() {
    use crate::http::reply::Reply;
    use axum::response::IntoResponse;
    let refusal = Problem::of(&headla_core::ApiError::forbidden());
    let sent_on = Reply::Refused("/admin/".into(), Box::new(refusal.clone())).into_response();
    assert_eq!(sent_on.status(), 303);
    assert_eq!(sent_on.headers()["location"], "/admin/");
    assert_eq!(problem_of(&sent_on), Some(&refusal));
    assert_eq!(sent_on.extensions().get::<Problem>(), None, "never sent");
    let shown = crate::http::error::ApiError(headla_core::ApiError::forbidden());
    assert_eq!(problem_of(&shown.into_response()), Some(&refusal));
    let plain = Reply::Redirect("/admin/".into()).into_response();
    assert_eq!(problem_of(&plain), None);
}

// The closest test is the first one, which reads a status and a code alone; here both say less than the log has to (issue #1377).
#[test]
fn a_refusal_the_answer_does_not_show_is_a_failed_authorization_with_its_reason() {
    let missing = headla_core::ApiError::invalid_query("no such field");
    let line = |e: &headla_core::ApiError| {
        let problem = Problem::of(e);
        let kind = kind_of_problem(&problem).unwrap_or(Kind::SequenceFail);
        describe(kind, &problem, "anonymous", &["r", "c", "GET", "/items/a"])
    };
    let refused = headla_core::ApiError::unseen::<()>(missing.clone(), "\"email\"\nis hidden");
    let said = "request=r client=c actor=anonymous method=GET path=/items/a status=400 code=INVALID_QUERY_PARAMETER fields=[]";
    let hidden = format!("event=authz_fail {said} reason=\"\"email\"\\nis hidden\"");
    assert_eq!(line(&refused.unwrap_err()), hidden);
    assert_eq!(
        line(&missing),
        format!("event=input_validation_fail {said}")
    );
    // A saved field that was deleted since is there for nobody, so no right was refused, also when the answer is that of a hidden one (issue #1524).
    for shown in [missing, headla_core::ApiError::forbidden()] {
        let gone = line(&headla_core::ApiError::gone::<()>(shown, "why").unwrap_err());
        assert!(gone.starts_with("event=input_validation_fail "), "{gone}");
        assert!(gone.ends_with(" reason=\"why\""), "{gone}");
    }
    // A value refused in a field that the answer may not name is a refused value (issue #1428).
    for (shown, event) in [
        (
            headla_core::ApiError::failed_validation("v"),
            "input_validation_fail",
        ),
        (
            headla_core::ApiError::InvalidForeignKey("f".into()),
            "input_validation_fail",
        ),
        (headla_core::ApiError::not_unique("u"), "business_rule_fail"),
    ] {
        let told = line(&headla_core::ApiError::unseen::<()>(shown, "why").unwrap_err());
        assert!(told.starts_with(&format!("event={event} ")), "{told}");
        assert!(told.ends_with(" reason=\"why\""), "{told}");
    }
}

#[test]
fn what_came_from_the_request_cannot_forge_a_line() {
    let problem = Problem {
        status: 400,
        code: "VALIDATION_FAILED",
        title: "t",
        detail: "d".into(),
        errors: vec![FieldError::new("title\r\nWARN forged", "m")],
        reference: None,
        members: Default::default(),
        source: None,
    };
    let line = describe(
        Kind::InputValidationFail,
        &problem,
        "token:x\n",
        &["req\u{1b}[31m", "10.0.0.1", "POST", "/items/a\r\nb"],
    );
    assert!(
        !line.contains('\n') && !line.contains('\r') && !line.contains('\u{1b}'),
        "{line:?}"
    );
    assert!(line.starts_with("event=input_validation_fail "), "{line}");
    assert!(line.contains("fields=[title\\r\\nWARN forged]"), "{line}");
}

// The closest test is `a_refusal_the_answer_does_not_show_is_a_failed_authorization_with_its_reason`: there the refusal knows its reason, here
// the reason was found before the router and the refusal knows nothing of it (issue #1429).
#[test]
fn a_withheld_old_key_explains_a_refusal_of_what_the_request_says_and_nothing_else() {
    use headla_core::items::unknown::{sort_field, written_field};
    use headla_core::ApiError as E;
    let kept = |key: &str, why: &str| (key.to_string(), why.to_string());
    let why = Some(Withheld(vec![
        kept("title", "\"headline\" is hidden"),
        kept("email", "\"contact\" is hidden"),
    ]));
    let event = |e: &E, why: Option<Withheld>| {
        let problem = told(Problem::of(e), why);
        let reason = unseen_reason(&problem).map(String::from);
        (kind_of_problem(&problem), reason)
    };
    let missing = E::invalid_query(sort_field("author.email"));
    let hidden = |reason: &str| (Some(Kind::AuthzFail), Some(reason.to_string()));
    let contact = hidden("\"contact\" is hidden");
    assert_eq!(event(&missing, why.clone()), contact);
    let written = E::invalid_payload(written_field("title", "posts"));
    assert_eq!(
        event(&written, why.clone()),
        hidden("\"headline\" is hidden")
    );
    // The answer cuts a long path before the key (issue #1705), and the log still knows which key it was.
    let long = |key: &str| E::invalid_query(sort_field(&format!("{}{key}", "author.".repeat(20))));
    assert_eq!(event(&long("email"), why.clone()), contact);
    // A refusal that knows its own reason keeps it.
    let known = E::unseen::<()>(missing.clone(), "its own").unwrap_err();
    assert_eq!(event(&known, why.clone()), hidden("its own"));
    let invalid = (Some(Kind::InputValidationFail), None);
    assert_eq!(event(&missing, None), invalid);
    // Refused for another key than the withheld ones, or for something else than a missing key.
    for other in [
        E::invalid_query(sort_field("nope")),
        long("nope"),
        E::invalid_query("\"email\" is too long."),
    ] {
        assert_eq!(event(&other, why.clone()), invalid);
    }
    let expired = (Some(Kind::SessionExpired), None);
    assert_eq!(event(&E::token_expired(), why), expired);
}

// Closest test: `what_came_from_the_request_cannot_forge_a_line`, which has one field with a hostile name; here every part is as long as a
// client can make it, and there are many fields (issue #1860).
#[test]
fn a_line_has_a_largest_length_whatever_the_request_holds() {
    let long = "x".repeat(100 * 1024);
    let line = |fields: usize| {
        let errors = (0..fields).map(|i| FieldError::new(format!("f{i}{long}"), "m"));
        let mut problem = Problem::of(&headla_core::ApiError::Invalid(errors.collect()));
        problem.source = headla_core::ApiError::unseen::<()>(
            headla_core::ApiError::failed_validation("v"),
            long.as_str(),
        )
        .err();
        let parts = [long.as_str(); 4];
        describe(Kind::InputValidationFail, &problem, &long, &parts)
    };
    let (some, many) = (line(20), line(5_000));
    assert!(some.contains("f19x") && !some.contains(",…]"), "{some}");
    assert!(many.contains("f19x") && many.contains(",…]"), "{many}");
    assert!(!many.contains("f20x"), "{many}");
    assert!(many.chars().count() < 6_000, "{}", many.len());
}
