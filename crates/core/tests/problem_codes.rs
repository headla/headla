//! The naming rule of the error codes (issue #97; RFC 9457 section 3.1.1: the `type` URI is the primary
//! identifier of a problem type; Google API Improvement Proposal AIP-193, "Error reason": UPPER_SNAKE_CASE,
//! `[A-Z][A-Z0-9_]+[A-Z0-9]`, at most 63 characters, unique, a reason and not a place). Codes are part of the
//! public API once published and can only be added to, so before the first release this test holds them to
//! one rule, and `docs/problems.md` has to say every one of them with its status and `type`.

use headla_core::{ApiError, FieldError, CODES};
use std::collections::BTreeMap;
use std::fs;

/// One of every variant of the error (the ones that share a code included).
fn all() -> Vec<ApiError> {
    let s = String::from;
    vec![
        ApiError::Forbidden,
        ApiError::ForbiddenBecause(s("column")),
        ApiError::Unseen {
            shown: Box::new(ApiError::InvalidQuery("q".into())),
            reason: "column".into(),
            gone: false,
        },
        ApiError::InvalidPayload("p".into()),
        ApiError::InvalidQuery("q".into()),
        ApiError::TooManyItems(s("m")),
        ApiError::InvalidCredentials,
        ApiError::InvalidToken,
        ApiError::TokenExpired,
        ApiError::NotFound(s("n")),
        ApiError::TooManyAttempts(61),
        ApiError::TooManyOpenRequests,
        ApiError::OtpRequired,
        ApiError::InvalidOtp,
        ApiError::TwoFactorSetupRequired,
        ApiError::SetupRequired,
        ApiError::SetupClosed,
        ApiError::FailedValidation(s("v")),
        ApiError::Invalid(vec![FieldError::new(s("title"), s("empty"))]),
        ApiError::NotUnique(s("u")),
        ApiError::Conflict(s("c")),
        ApiError::not_applicable(s("foreign_key_table"), s("only for a relation")),
        ApiError::InvalidForeignKey(s("f")),
        ApiError::UnknownReference(FieldError::new("author", "no such item")),
        ApiError::RouteNotFound(s("r")),
        ApiError::MethodNotAllowed(s("m")),
        ApiError::UnsupportedMediaType(s("t")),
        ApiError::BodyTooSlow,
        ApiError::BodyTooLarge,
        ApiError::AddressTooLong,
        ApiError::UnservableRange(s("r")),
        ApiError::Unavailable(s("a")),
        ApiError::TookTooLong,
        ApiError::Busy(10),
        ApiError::Internal(s("i")),
    ]
}

/// AIP-193: `[A-Z][A-Z0-9_]+[A-Z0-9]`, at most 63 characters.
fn follows_the_pattern(code: &str) -> bool {
    let b = code.as_bytes();
    b.len() >= 3
        && b.len() <= 63
        && b[0].is_ascii_uppercase()
        && b[1..b.len() - 1]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_')
        && (b[b.len() - 1].is_ascii_uppercase() || b[b.len() - 1].is_ascii_digit())
}

/// The words of the database and of the shape of the data: a client has no business with them.
const STORAGE_WORDS: [&str; 9] = [
    "RECORD", "ROW", "COLUMN", "TABLE", "KEY", "SQL", "PAYLOAD", "DB", "DATABASE",
];

/// What an HTTP status is called: a code that is only this says nothing the `status` does not.
const STATUS_NAMES: [&str; 13] = [
    "BAD_REQUEST",
    "UNAUTHORIZED",
    "FORBIDDEN",
    "NOT_FOUND",
    "METHOD_NOT_ALLOWED",
    "CONFLICT",
    "UNSUPPORTED_MEDIA_TYPE",
    "TOO_MANY_REQUESTS",
    "INTERNAL_SERVER_ERROR",
    "SERVICE_UNAVAILABLE",
    "UNPROCESSABLE_ENTITY",
    "GONE",
    "REQUEST_TIMEOUT",
];

#[test]
fn every_code_follows_the_pattern_and_the_length_of_aip_193() {
    for code in CODES {
        assert!(
            follows_the_pattern(code),
            "{code} is not [A-Z][A-Z0-9_]+[A-Z0-9], 63 at most"
        );
    }
    for bad in [
        "error",
        "_X",
        "X_",
        "1ABC",
        "AB",
        "A".repeat(64).as_str(),
        "NOT-ALLOWED",
    ] {
        assert!(!follows_the_pattern(bad), "{bad} should not pass");
    }
    assert!(follows_the_pattern(&"A".repeat(63)));
}

#[test]
fn a_code_names_a_reason_never_a_storage_detail_and_never_only_a_status() {
    for code in CODES {
        assert!(
            !STATUS_NAMES.contains(&code),
            "{code} is only the name of a status"
        );
        for word in code.split('_') {
            assert!(
                !STORAGE_WORDS.contains(&word),
                "{code} names a storage detail: {word}"
            );
        }
    }
}

#[test]
fn no_two_problems_share_a_code_and_one_problem_has_one_status_and_one_title() {
    let mut seen: BTreeMap<&str, (u16, &str)> = BTreeMap::new();
    for e in all() {
        let kind = (e.status(), e.title());
        let known = seen.entry(e.code()).or_insert(kind);
        assert_eq!(*known, kind, "{} is two different problems", e.code());
    }
    let mut codes: Vec<&str> = CODES.to_vec();
    codes.sort_unstable();
    let before = codes.len();
    codes.dedup();
    assert_eq!(codes.len(), before, "a code is listed twice");
    assert_eq!(seen.len(), CODES.len(), "every code belongs to a problem");
    let mut titles: Vec<&str> = seen.values().map(|(_, t)| *t).collect();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), CODES.len(), "a title is shared by two codes");
}

fn problems_doc() -> String {
    let path =
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../docs/problems.md");
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn the_documentation_states_the_rule_and_lists_every_code_with_its_status_and_type() {
    let doc = problems_doc();
    assert!(
        doc.contains("## The naming rule") && doc.contains("AIP-193"),
        "the rule is written"
    );
    assert!(
        doc.contains("[A-Z][A-Z0-9_]+[A-Z0-9]") && doc.contains("63"),
        "with its pattern and length"
    );
    let mut seen = std::collections::BTreeSet::new();
    for e in all() {
        if !seen.insert(e.code()) {
            continue;
        }
        let kebab = e.code().to_ascii_lowercase().replace('_', "-");
        let table_row = format!(
            "| `{}` | {} | `https://headla.com/problems/{kebab}` | {} |",
            e.code(),
            e.status(),
            e.title()
        );
        assert!(
            doc.contains(&table_row),
            "the table of docs/problems.md lacks: {table_row}"
        );
        let section = format!(
            "### `{}`\n`https://headla.com/problems/{kebab}` · **{}** · {}",
            e.code(),
            e.status(),
            e.title()
        );
        assert!(
            doc.contains(&section),
            "the section of docs/problems.md lacks: {section}"
        );
    }
}
