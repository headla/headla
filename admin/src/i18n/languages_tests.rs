//! The languages of the admin: found from the files, each with its name and direction, and the best fit for what a browser asks for.

use super::*;
use crate::i18n::plural;

#[test]
fn the_admin_has_english_and_arabic_each_with_its_own_name() {
    let all = all();
    let tags: Vec<&str> = all.iter().map(|l| l.tag.as_str()).collect();
    for tag in ["ar", "en"] {
        assert!(tags.contains(&tag), "{tags:?}");
    }
    // `qaa` is reserved for private use, so it can never be a language of the admin; adding one (a `.ftl` file) breaks no test.
    assert!(!tags.contains(&"qaa"), "{tags:?}");
    let name = |tag: &str| all.iter().find(|l| l.tag == tag).map(|l| l.name.clone());
    assert_eq!(name("en").as_deref(), Some("English"));
    assert_eq!(name("ar").as_deref(), Some("العربية"));
}

#[test]
fn arabic_is_written_from_right_to_left_and_the_others_from_left_to_right() {
    assert!(is_rtl("ar"));
    for tag in ["en", "qaa", "nope"] {
        assert!(!is_rtl(tag), "{tag}");
    }
    assert!(all().iter().all(|l| l.rtl == (l.tag == "ar")));
}

#[test]
fn what_a_browser_asks_for_becomes_the_best_language_the_admin_has() {
    for (wanted, tag) in [
        ("qaa", "en"),
        ("qaa-CA", "en"),
        ("QAA-zz", "en"),
        ("ar-EG", "ar"),
        ("en-GB", "en"),
        ("qaa_BR", "en"),
        ("zz", "en"),
        ("", "en"),
        ("<script>", "en"),
    ] {
        assert_eq!(negotiate(wanted), tag, "{wanted}");
    }
}

#[test]
fn a_language_that_is_not_there_has_no_messages() {
    assert!(catalogue("ar").is_some_and(|c| c.get("language-name").is_some()));
    assert!(catalogue("qaa").is_none());
    assert!(catalogue("zz").is_none());
}

// Closest test: `a_selector_picks_the_plural_form_of_the_language` (bundle_tests.rs) checks the forms of one catalogue; these two check
// where the rule comes from (the file), which needs the file list and a planted catalogue that test does not have.
#[test]
fn every_language_file_names_a_known_plural_rule() {
    for (tag, text) in FILES {
        let c = Catalogue::parse(text).unwrap();
        let name = c.get("language-plural");
        assert!(
            name.is_some_and(plural::is_rule),
            "{tag}: language-plural is {name:?}"
        );
    }
}

#[test]
fn the_plural_rule_comes_from_the_language_file() {
    let planted = Catalogue::parse("language-plural = arabic\n").unwrap();
    assert_eq!(plural::category_in(&planted, 3), "few");
    let english = Catalogue::parse("language-plural = one-other\n").unwrap();
    assert_eq!(plural::category_in(&english, 3), "other");
    // A rule no language of the admin uses yet: zero reads as one.
    let french = Catalogue::parse("language-plural = zero-one-other\n").unwrap();
    assert_eq!(
        [0, 1, 2].map(|n| plural::category_in(&french, n)),
        ["one", "one", "other"]
    );
    // A file without a rule, or with an unknown one, falls back to English's.
    assert_eq!(plural::category_in(&Catalogue::default(), 1), "one");
    // The tag of an admin language reads its own file; a tag the admin lacks uses English.
    assert_eq!(plural::category("ar", 3), "few");
    assert_eq!(plural::category("ar-EG", 3), "few");
    assert_eq!(plural::category("qaa", 0), "other");
}

// Closest test: `the_plural_rule_comes_from_the_language_file` checks the category the rule gives; this one checks the single registry
// lookup `rule` and the note a catalogue without a known rule earns (the console line), which that test cannot see.
#[test]
fn one_lookup_finds_a_rule_and_a_catalogue_without_one_is_noted() {
    assert!(plural::rule("arabic").is_some());
    assert!(plural::rule(" one-other ").is_some(), "the name is trimmed");
    assert!(plural::rule("klingon").is_none());
    let known = Catalogue::parse("language-plural = arabic\n").unwrap();
    assert_eq!(plural::problem_in(&known), None);
    let unknown = Catalogue::parse("language-plural = klingon\n").unwrap();
    let said = plural::problem_in(&unknown).unwrap_or_default();
    assert!(said.contains("klingon"), "{said}");
    let none = plural::problem_in(&Catalogue::default()).unwrap_or_default();
    assert!(none.contains("language-plural"), "{none}");
    // An exact tag is looked up before `negotiate`, which here would map it elsewhere; a miss falls back to what `negotiate` picks.
    let find = |t: &str| match t {
        "x" => Some("exact"),
        "y" => Some("negotiated"),
        _ => None,
    };
    assert_eq!(
        plural::exact_then_negotiated("x", find, |_| "y".into()),
        Some("exact")
    );
    assert_eq!(
        plural::exact_then_negotiated("z", find, |_| "y".into()),
        Some("negotiated")
    );
    assert_eq!(
        plural::exact_then_negotiated("z", find, |_| "q".into()),
        None
    );
    assert_eq!(plural::category("AR", 3), "few");
}

// Closest test: `every_language_file_names_a_known_plural_rule` reads the rule of each file; this one reads each selector message and
// asks that it has a form for every category the rule can give, so Arabic cannot keep two forms (issue #238).
#[test]
fn every_selector_of_a_language_file_has_a_form_for_each_category_of_its_rule() {
    for (tag, text) in FILES {
        let c = Catalogue::parse(text).unwrap();
        let mut needed: Vec<&str> = (0..=300).map(|n| plural::category_in(&c, n)).collect();
        needed.sort_unstable();
        needed.dedup();
        for key in c.keys() {
            let message = c.get(key).unwrap_or_default();
            if !message.contains("$count ->") && !message.contains("$all ->") {
                continue;
            }
            for category in &needed {
                assert!(
                    message.contains(&format!("[{category}]")),
                    "{tag}: `{key}` has no [{category}] form"
                );
            }
        }
    }
}
