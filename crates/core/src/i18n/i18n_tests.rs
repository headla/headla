//! The server's own words in the language of the reader (issue #239): the language picked from `Accept-Language`, the
//! message of that language, English as the fallback.
//!
//! Closest tests: `admin/src/i18n/languages_tests.rs` (the admin's own negotiation of one tag) and
//! `crates/core/src/error/error_tests.rs` (the English problem texts). Neither can be extended: the admin's catalogue is
//! not compiled into the server, and the error tests know nothing of languages.

use super::*;

#[test]
fn the_best_language_of_the_header_wins_by_its_weight() {
    assert_eq!(negotiate("ar-EG,ar;q=0.9,en;q=0.8"), "ar");
    assert_eq!(negotiate("en;q=0.5, ar;q=0.9"), "ar");
    assert_eq!(negotiate("AR"), "ar");
    assert_eq!(
        negotiate("fr-FR, ar;q=0.1"),
        "ar",
        "a language Headla lacks is passed over"
    );
    // A weight is 0 to 1 with at most three decimals (RFC 9110, section 12.4.2): an entry with any other weight is skipped.
    for header in [
        "en;q=abc, ar;q=0.5",
        "en;q=, ar;q=0.5",
        "en;q=9, ar;q=0.5",
        "en;q=0.12345, ar;q=0.5",
        "en;q=0.5000, ar;q=0.5",
    ] {
        assert_eq!(negotiate(header), "ar", "{header:?}");
    }
    assert_eq!(negotiate("ar;q=1.000, en;q=0.999"), "ar");
    assert_eq!(
        negotiate("ar;q=0.5, en;q=0.5"),
        "ar",
        "of two equal weights the first wins"
    );
}

#[test]
fn a_header_with_no_known_language_is_english() {
    for header in ["", "fr", "*", "de;q=1, es", "ar;q=0", ";;;", "en-GB"] {
        assert_eq!(negotiate(header), "en", "{header:?}");
    }
}

#[test]
fn a_message_is_in_the_language_asked_for_and_english_otherwise() {
    assert_eq!(text("ar", "role-anon-name", &[]).as_deref(), Some("مجهول"));
    assert_eq!(
        text("en", "role-anon-name", &[]).as_deref(),
        Some("Anonymous")
    );
    assert_eq!(
        text("fr", "role-anon-name", &[]).as_deref(),
        Some("Anonymous")
    );
    assert_eq!(text("ar", "no-such-message", &[]), None);
}

#[test]
fn placeholders_are_filled_in() {
    assert_eq!(
        text(
            "en",
            "problem-reference",
            &[("detail", "Broken."), ("reference", "r-1")]
        )
        .as_deref(),
        Some("Broken. Reference: r-1.")
    );
}

#[test]
fn a_problem_title_follows_the_language() {
    assert_eq!(problems::title("ar", "PERMISSION_DENIED"), "الإذن مرفوض");
    assert_eq!(
        problems::title("en", "PERMISSION_DENIED"),
        "Permission denied"
    );
    assert_eq!(problems::title("fr", "TOKEN_EXPIRED"), "Token expired");
}

#[test]
fn a_fixed_problem_message_follows_the_language() {
    let wrong = crate::ApiError::invalid_credentials();
    assert_eq!(
        problems::detail("ar", &wrong),
        "البريد الإلكتروني أو كلمة المرور غير صحيحة."
    );
    assert_eq!(
        problems::detail("en", &wrong),
        "Incorrect email or password."
    );
    let wait = crate::ApiError::TooManyAttempts(61);
    assert_eq!(
        problems::detail("en", &wait),
        "Too many attempts. Try again in 2 minutes."
    );
    assert_eq!(
        problems::detail("en", &crate::ApiError::TooManyAttempts(5)),
        "Too many attempts. Try again in 1 minute."
    );
    assert!(
        problems::detail("ar", &wait).contains('2'),
        "{}",
        problems::detail("ar", &wait)
    );
}

#[test]
fn a_message_that_has_no_translation_stays_english() {
    let own = crate::ApiError::not_found("Collection \"posts\" was not found.");
    assert_eq!(
        problems::detail("ar", &own),
        "Collection \"posts\" was not found."
    );
    let inside = crate::ApiError::internal("SELECT failed");
    assert_eq!(problems::detail("ar", &inside), "خطأ داخلي في الخادم.");
    assert!(!problems::detail("en", &inside).contains("SELECT"));
}

/// Every error whose message is fixed (`ApiError::wording`) has that message in every language, and English says what the
/// error says; a message built from names has no key and stays as the error wrote it.
#[test]
fn the_english_catalogue_says_what_the_errors_say() {
    use crate::error::Wording;
    let mut errors = crate::error::one_of_each();
    errors.extend([
        crate::ApiError::TooManyAttempts(1),
        crate::ApiError::TooManyAttempts(600),
    ]);
    let fixed = errors
        .iter()
        .filter(|e| e.wording() != Wording::Built)
        .count();
    assert!(fixed >= 11, "only {fixed} fixed messages");
    for e in &errors {
        assert_eq!(problems::title("en", e.code()), e.title(), "{e:?}");
        assert_eq!(problems::detail("en", e), e.public_message(), "{e:?}");
        let key = problems::detail_key(e);
        assert_eq!(key.is_some(), e.wording() != Wording::Built, "{e:?}");
        for tag in tags() {
            if let Some((key, _)) = &key {
                assert!(message(tag, key).is_some(), "{tag} lacks {key}");
            }
        }
    }
    // A fixed message in the catalogue belongs to an error that says its message is fixed: one marked as built from names
    // would never be translated.
    let used: Vec<String> = errors
        .iter()
        .filter_map(|e| problems::detail_key(e).map(|(key, _)| key))
        .collect();
    for key in keys("en") {
        let fixed_message = key.starts_with("problem-") && key.contains("-detail");
        assert!(
            !fixed_message || used.iter().any(|k| k == key),
            "{key} has no error"
        );
    }
}

#[test]
fn built_in_role_names_follow_the_language_until_renamed() {
    use crate::access::{Role, ANON_ROLE};
    let anon = Role {
        id: ANON_ROLE.into(),
        key: Some("anon".into()),
        name: "Anonymous".into(),
        description: "Visitors who are not signed in".into(),
        is_superuser: false,
        require_two_factor: false,
        admin_access: true,
        based_on: None,
        ip_allow: vec![],
    };
    let (name, about) = builtin::role_words("ar", &anon);
    assert_eq!(
        (name.as_str(), about.as_str()),
        ("مجهول", "الزوار الذين لم يسجلوا الدخول")
    );
    let renamed = Role {
        name: "Visitors".into(),
        ..anon.clone()
    };
    assert_eq!(
        builtin::role_words("ar", &renamed).0,
        "Visitors",
        "a name a person gave is theirs"
    );
    let admin = Role::administrator("x");
    assert_eq!(builtin::role_words("ar", &admin).0, "المسؤول");
    let own = Role {
        id: "y".into(),
        key: None,
        name: "Anonymous".into(),
        ..anon
    };
    assert_eq!(
        builtin::role_words("ar", &own).0,
        "Anonymous",
        "only a built-in role is translated"
    );
}

#[test]
fn system_field_help_follows_the_language_and_typed_help_stays() {
    let pk = crate::model::Field::primary_key();
    let key = builtin::help_key(&Default::default(), &pk);
    let key = key.as_deref();
    assert_eq!(
        builtin::field_help("ar", key, &pk.help_text),
        "المفتاح الأساسي، يُعيَّن تلقائيًا"
    );
    assert_eq!(builtin::field_help("en", key, &pk.help_text), pk.help_text);
    assert_eq!(
        builtin::field_help("ar", key, "Shown on the cover"),
        "Shown on the cover"
    );
}

#[test]
fn operator_names_follow_the_language() {
    assert_eq!(builtin::operator_label("ar", "_eq"), "يساوي");
    assert_eq!(builtin::operator_label("en", "_eq"), "equals");
    assert_eq!(builtin::operator_label("ar", "_nope"), "_nope");
}

#[test]
fn every_operator_and_every_problem_code_has_an_english_message() {
    for op in crate::items::operators::shared().all() {
        let key = format!(
            "operator-{}",
            op.id().trim_start_matches('_').replace('_', "-")
        );
        // The message itself, not `operator_label`, which falls back to the label of the registry.
        assert_eq!(message("en", &key), Some(op.meta().label), "{}", op.id());
    }
    for code in crate::CODES {
        assert!(
            message("en", &problems::title_key(code)).is_some(),
            "{code}"
        );
    }
}

/// The languages of the admin (its `admin/locales/<tag>.ftl` files).
fn admin_languages() -> Vec<String> {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../admin/locales");
    let mut tags: Vec<String> = std::fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .filter_map(|f| {
                    f.file_name()
                        .to_str()?
                        .strip_suffix(".ftl")
                        .map(String::from)
                })
                .collect()
        })
        .unwrap_or_default();
    tags.sort();
    tags
}

#[test]
fn every_language_of_the_admin_has_every_server_message() {
    let admin = admin_languages();
    assert!(admin.len() >= 2, "admin languages not found: {admin:?}");
    assert_eq!(
        tags(),
        admin,
        "the server speaks exactly the languages of the admin"
    );
    for tag in &admin {
        let missing: Vec<&str> = keys("en")
            .into_iter()
            .filter(|k| message(tag, k).is_none())
            .collect();
        assert!(missing.is_empty(), "{tag} lacks {missing:?}");
    }
}

#[test]
fn a_problem_code_without_a_message_in_a_language_fails_the_check() {
    let lacking = missing_problems(&|tag, key| {
        (tag != "ar" || key != "problem-token-expired").then_some("x")
    });
    assert_eq!(lacking, vec!["ar: TOKEN_EXPIRED".to_string()]);
    assert!(missing_problems(&|tag, key| message(tag, key)).is_empty());
}
