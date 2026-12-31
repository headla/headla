//! Message rules over the real tree: every `t!` key exists in `admin/locales/en.ftl`, every key of the file
//! is used, and the other languages have no key of their own. Each rule is shown on planted text too.

use headla_arch::messages::{catalogue_keys, keys_used, problems, untranslated};
use headla_arch::source_scan::{files, root};
use std::fs;

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

#[test]
fn every_key_used_exists_and_every_key_is_used() {
    let english = fs::read_to_string(root().join("admin/locales/en.ftl")).unwrap_or_default();
    let used = keys_used(&files("admin/src", &["rs"]));
    let others: Vec<_> = files("admin/locales", &["ftl"])
        .into_iter()
        .filter(|(p, _)| !p.ends_with("/en.ftl"))
        .collect();
    assert!(used.len() >= 10, "{} keys used", used.len());
    assert_eq!(problems(&english, &used, &others), Vec::<String>::new());
}

#[test]
fn every_language_has_every_message_of_english() {
    let english = fs::read_to_string(root().join("admin/locales/en.ftl")).unwrap_or_default();
    let others: Vec<_> = files("admin/locales", &["ftl"])
        .into_iter()
        .filter(|(p, _)| !p.ends_with("/en.ftl"))
        .collect();
    assert!(!others.is_empty(), "ar is there");
    assert_eq!(untranslated(&english, &others), Vec::<String>::new());
}

#[test]
fn a_language_that_lacks_a_message_is_found() {
    let english = "a-one = A\nb-two = B\n";
    let others = [
        pair("admin/locales/ar.ftl", "a-one = A\n"),
        pair("admin/locales/de.ftl", "a-one = A\nb-two = B\n"),
    ];
    assert_eq!(
        untranslated(english, &others),
        ["admin/locales/ar.ftl: `b-two` is not translated"]
    );
}

#[test]
fn keys_are_read_from_a_fluent_file() {
    let keys = catalogue_keys("# note\n## group\na-b = One\n    more\nc = Two { $n }\n");
    assert_eq!(keys.into_iter().collect::<Vec<_>>(), ["a-b", "c"]);
}

#[test]
fn used_keys_are_found_in_code_but_not_in_comments_words_or_the_i18n_folder() {
    let sources = [
        pair(
            "admin/src/a.rs",
            "let x = t!(\"a-one\");\n// t!(\"gone\")\nlet y = format!(\"z\");\n",
        ),
        pair(
            "admin/src/b.rs",
            "rsx! { {t!(\"b-two\", n = 3)} } let q = t!( \"b-three\" );\n",
        ),
        pair(
            "admin/src/i18n/macros.rs",
            "//! t!(\"doc\")\nlet d = t!(\"doc-two\");\n",
        ),
        pair("crates/core/src/c.rs", "t!(\"other\")\n"),
    ];
    let keys: Vec<String> = keys_used(&sources).into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys, ["a-one", "b-two", "b-three"]);
    let later = [pair(
        "admin/src/d.rs",
        "const L: &str = key!(\"d-later\");\nlet x = monkey!(\"no\");\n",
    )];
    let keys: Vec<String> = keys_used(&later).into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys, ["d-later"], "a key looked up later counts as used");
}

/// A list that comes from the core has one message per word: its prefix counts as the use of those keys (closest test:
/// `planted_gaps_are_found`, which plants the other gaps; this case needs its own text, so it is a test of its own).
#[test]
fn a_prefix_uses_every_key_that_starts_with_it() {
    let english = "a-one = A\nfont-x = X\nfont-y = Y\n";
    let used = [
        pair("a-one", "admin/src/a.rs"),
        pair("font-", "admin/src/b.rs"),
    ];
    assert_eq!(problems(english, &used, &[]), Vec::<String>::new());
    let found = keys_used(&[pair("admin/src/b.rs", "let p = key_prefix!(\"font-\");\n")]);
    assert_eq!(found, [pair("font-", "admin/src/b.rs")]);
    let used = [pair("a-one", "admin/src/a.rs")];
    assert_eq!(problems(english, &used, &[]).len(), 2);
    // A prefix that starts no key (a typo, or a stray `t!("x-")`) is reported, not skipped.
    let typo = [
        pair("a-one", "admin/src/a.rs"),
        pair("font-", "admin/src/b.rs"),
        pair("fnt-", "admin/src/c.rs"),
    ];
    assert_eq!(
        problems(english, &typo, &[]),
        ["admin/src/c.rs: prefix \"fnt-\" starts no key of en.ftl"]
    );
}

#[test]
fn planted_gaps_are_found() {
    let english = "a-one = A\nb-two = B\nunused = U\n";
    let used = [
        pair("a-one", "admin/src/a.rs"),
        pair("b-two", "admin/src/b.rs"),
        pair("missing", "admin/src/c.rs"),
    ];
    let others = [pair("admin/locales/ar.ftl", "a-one = A\nextra = X\n")];
    assert_eq!(
        problems(english, &used, &others),
        [
            "admin/locales/ar.ftl: `extra` is not in en.ftl",
            "admin/src/c.rs: t!(\"missing\") is not in en.ftl",
            "en.ftl: `unused` is not used by any t!",
        ]
    );
}
