//! Tests of the password policy: the lengths of NIST SP 800-63B-4 section 3.1.1.2, no
//! composition rules, and the context-specific blocklist.

use super::*;

fn ctx() -> PolicyContext<'static> {
    PolicyContext {
        project_name: "Corner Shop",
        email: "Ann.Lee+work@Example.com",
        first_name: "Ann",
        last_name: "Lee",
    }
}

fn refused(password: &str, required: usize) -> String {
    check_password(password, required, &ctx())
        .err()
        .map(|e| e.public_message())
        .unwrap_or_default()
}

#[test]
fn an_account_without_two_factor_needs_fifteen_and_one_with_it_twelve() {
    // The lengths decided in issue #66, pinned.
    assert_eq!(required_length(15, false), 15);
    assert_eq!(required_length(15, true), 12);
    // The project may ask for more for an account without it; the setting never lowers it.
    assert_eq!(required_length(20, false), 20);
    assert_eq!(required_length(8, false), 15);
    // Never under eight, whatever is asked.
    assert!(required_length(0, true) >= MIN_ABSOLUTE && required_length(0, false) >= MIN_ABSOLUTE);
    assert_eq!(MIN_ABSOLUTE, 8);
}

#[test]
fn length_is_counted_in_characters_and_has_a_ceiling() {
    let phrase = "lower case words only ok";
    assert!(check_password(&phrase[..15], 15, &ctx()).is_ok());
    assert!(refused(&phrase[..14], 15).contains("at least 15"));
    assert!(check_password(&phrase[..12], 12, &ctx()).is_ok());
    // Unicode code points count once each.
    assert!(check_password("pässwörd-mit-üml", 15, &ctx()).is_ok());
    let longest = "k7#q".repeat(MAX_PASSWORD_LEN / 4);
    assert_eq!(refused(&longest, 15), "", "128 characters");
    assert!(refused(&format!("{longest}x"), 15).contains("at most 128"));
}

#[test]
fn there_are_no_composition_rules() {
    // A passphrase of lower-case words with spaces passes (issue #65); so do digits only
    // and letters only, as long as the length and the blocklist are met.
    assert!(check_password("correct horse battery", 15, &ctx()).is_ok());
    assert!(check_password("sixteen words here", 16, &ctx()).is_ok());
    assert!(check_password("onlylowercaseletters", 15, &ctx()).is_ok());
    assert!(check_password("ONLYUPPERCASELETTERS", 15, &ctx()).is_ok());
    assert!(check_password("39485720183746592", 15, &ctx()).is_ok());
}

#[test]
fn the_context_words_are_the_project_the_product_the_email_and_the_name() {
    let words = context_words(&ctx());
    for expected in [
        "cornershop",
        "headla",
        "annleeworkexamplecom",
        "annleework",
        "annlee",
        "leeann",
        "work",
    ] {
        assert!(
            words.contains(&expected.to_string()),
            "{expected} in {words:?}"
        );
    }
    // Words under three letters are no use as a rule.
    assert!(!words.iter().any(|w| w.chars().count() < 3), "{words:?}");
}

#[test]
fn a_password_made_of_a_context_word_is_refused_alone_and_with_digits_years_and_symbols() {
    for p in [
        "CornerShop2026!!!!",
        "corner shop 2026 2026",
        "corner-shop-1234567890",
        "2026cornershop2026",
        "Headla123456789012",
        "Ann.Lee+work@Example.com",
        "ann.lee+work1234567890",
        "AnnLee-2026-2026-2026",
        "lee ann 1990 1990 1990",
    ] {
        let why = refused(p, 12);
        assert!(why.contains("project name"), "{p}: {why}");
    }
    // The same words inside a longer, different password are not "the" word (NIST compares the
    // whole password, not substrings).
    for p in [
        "my corner shop is great",
        "headla is a tool for me",
        "ann likes lee a lot",
    ] {
        assert!(check_password(p, 12, &ctx()).is_ok(), "{p}");
    }
}

#[test]
fn a_person_without_a_name_or_project_has_only_the_product_and_the_email() {
    let bare = PolicyContext {
        email: "root@example.com",
        ..PolicyContext::default()
    };
    assert!(check_password("Headla-2026-2026-2026", 12, &bare).is_err());
    assert!(check_password("root 1234567890 1234", 12, &bare).is_err());
    assert!(check_password("a different phrase", 12, &bare).is_ok());
}

#[test]
fn common_and_patterned_passwords_are_still_refused() {
    assert!(refused("passwordpassword", 12).contains("too common"));
    assert!(refused("dragon2026202620", 12).contains("too common"));
    assert!(refused("abcdefghijklmnop", 12).contains("predictable"));
    assert!(refused("aaaaaaaaaaaaaaaa", 12).contains("predictable"));
    let e = check_password("short", 15, &ctx()).err();
    assert_eq!(
        e.map(|e| e.field_errors()[0].field.clone()).as_deref(),
        Some("password")
    );
}

#[test]
fn long_passphrases_with_spaces_and_unicode_are_accepted_up_to_the_maximum() {
    // NIST SP 800-63B-4 section 3.1.1.2 and ASVS V6.2.9: at least 64 characters, any
    // characters (spaces, Unicode), each code point counted as one character.
    let phrase: String = "correct horse battery staple ".repeat(3);
    assert!(phrase.chars().count() >= 64);
    assert!(check_password(&phrase, 15, &ctx()).is_ok());
    let unicode = "Zażółć gęślą jaźń — 密码 ünïcödé pass";
    assert!(check_password(unicode, 15, &ctx()).is_ok());
    let longest = "k7#q".repeat(MAX_PASSWORD_LEN / 4);
    assert_eq!(longest.chars().count(), MAX_PASSWORD_LEN);
    assert!(check_password(&longest, 15, &ctx()).is_ok());
    assert!(check_password(&format!("{longest}x"), 15, &ctx()).is_err());
}
