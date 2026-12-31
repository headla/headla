//! Tests of the message catalogue: reading a Fluent file, the placeholders, the missing key, and the
//! English file of the admin itself.

use super::*;

#[test]
fn messages_comments_and_longer_texts_are_read() {
    let c = Catalogue::parse(
        "# a comment\nauth-title = Welcome back\n\nauth-note = First line\n    second line\n",
    )
    .unwrap();
    assert_eq!(c.get("auth-title"), Some("Welcome back"));
    assert_eq!(c.get("auth-note"), Some("First line\nsecond line"));
    assert_eq!(c.keys(), ["auth-note", "auth-title"]);
    assert_eq!(c.get("other"), None);
}

#[test]
fn a_wrong_line_is_an_error_that_names_the_line() {
    for (text, part) in [
        ("no equals sign\n", "line 1: no `=`"),
        ("Bad_Key = x\n", "is not a key"),
        ("a-b = x\na-b = y\n", "line 2: `a-b` is there twice"),
        ("    orphan\n", "line 1: text without a key"),
        ("a = x\n\n    orphan\n", "line 3: text without a key"),
    ] {
        let error = Catalogue::parse(text).unwrap_err();
        assert!(error.contains(part), "{text:?}: {error}");
    }
}

#[test]
fn placeholders_are_filled_and_a_missing_key_gives_the_key() {
    let c = Catalogue::parse("footer = Headla v{ $version } ({ $version })\nplain = Hi\n").unwrap();
    assert_eq!(
        c.format("footer", &[("version", "1.2")]),
        "Headla v1.2 (1.2)"
    );
    assert_eq!(
        c.format("footer", &[]),
        "Headla v{ $version } ({ $version })"
    );
    assert_eq!(c.format("plain", &[("x", "y")]), "Hi");
    assert_eq!(c.format("nothing-here", &[]), "nothing-here");
}

#[test]
fn the_english_file_of_the_admin_reads_and_every_message_has_text() {
    let c = Catalogue::parse(ENGLISH).unwrap();
    assert!(c.keys().len() >= 10, "{} messages", c.keys().len());
    for key in c.keys() {
        assert!(!c.get(key).unwrap_or_default().is_empty(), "{key}");
    }
    assert_eq!(english().get("auth-login-title"), Some("Welcome back"));
}

#[test]
fn a_brace_that_is_text_is_written_as_a_string_in_a_placeable() {
    let c = Catalogue::parse("example = Filter { \"{\" }\"a\": { $x }{ \"}\" }\n").unwrap();
    assert_eq!(c.format("example", &[("x", "1")]), "Filter {\"a\": 1}");
}

const SESSIONS: &str = "ended =\n    Ended { $count ->\n        [zero] no sessions\n        [one] one session\n        [two] two sessions\n        [few] a few ({ $count }) sessions\n        [many] many ({ $count }) sessions\n       *[other] { $count } sessions\n    } here.\n";

#[test]
fn a_selector_picks_the_plural_form_of_the_language() {
    // English: one and other. Arabic: zero, one, two, few (3-10), many (11-99), other (100).
    let c = Catalogue::parse(SESSIONS).unwrap();
    let say = |tag: &str, n: &str| c.format_in(tag, "ended", &[("count", n)]);
    assert_eq!(say("en", "1"), "Ended one session here.");
    assert_eq!(say("en", "0"), "Ended 0 sessions here.");
    assert_eq!(say("en", "2"), "Ended 2 sessions here.");
    for (n, want) in [
        ("0", "no sessions"),
        ("1", "one session"),
        ("2", "two sessions"),
        ("3", "a few (3) sessions"),
        ("10", "a few (10) sessions"),
        ("11", "many (11) sessions"),
        ("99", "many (99) sessions"),
        ("100", "100 sessions"),
    ] {
        assert_eq!(say("ar", n), format!("Ended {want} here."), "{n}");
    }
}

#[test]
fn a_selector_without_a_number_takes_the_default_form() {
    let c = Catalogue::parse(SESSIONS).unwrap();
    assert_eq!(c.format("ended", &[]), "Ended { $count } sessions here.");
}

#[test]
fn the_sign_out_everywhere_messages_read_naturally_in_each_form() {
    let say = |tag: &str, text: &str, key: &str, n: &str| {
        Catalogue::parse(text)
            .unwrap()
            .format_in(tag, key, &[("count", n)])
    };
    let why = "users-account-sign-out-all-why";
    assert!(say("en", ENGLISH, why, "1").ends_with("This ends your only session (this one)."));
    assert!(say("en", ENGLISH, why, "2")
        .ends_with("This ends all 2 of your sessions, this one included."));
    let done = "users-account-signed-out-everywhere";
    assert_eq!(
        say("en", ENGLISH, done, "1"),
        "Signed out everywhere. 1 session ended."
    );
    assert_eq!(
        say("en", ENGLISH, done, "3"),
        "Signed out everywhere. 3 sessions ended."
    );
    let arabic = include_str!("../../locales/ar.ftl");
    let forms: Vec<String> = ["0", "1", "2", "3", "11", "100"]
        .iter()
        .map(|n| say("ar", arabic, done, n))
        .collect();
    assert_eq!(
        forms
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        6,
        "{forms:?}"
    );
    assert!(forms[4].ends_with("انتهت 11 جلسة."), "{}", forms[4]);
}
