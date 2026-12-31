//! Writing in the language of the admin: the message of that language, the English one when it lacks it, the key when no one has it,
//! and the locale that dates and numbers are written in.

use super::*;

/// Run `f` in language `tag` and put English back (the language is kept for the thread).
fn in_language<T>(tag: &str, f: impl FnOnce() -> T) -> T {
    set_language(tag);
    let out = f();
    set_language("en");
    out
}

#[test]
fn the_admin_is_in_english_until_a_language_is_set_and_a_language_it_has_not_is_english() {
    assert_eq!(language(), "en");
    assert_eq!(set_language("zz"), "en");
    assert_eq!(set_language("qaa-CA"), "en");
    assert_eq!(set_language("ar-EG"), "ar");
    assert_eq!(language(), "ar");
    set_language("en");
}

#[test]
fn a_message_is_written_in_the_language_of_the_admin() {
    assert_eq!(text("auth-login-submit", &[]), "Sign in");
    assert_eq!(
        in_language("ar", || text("auth-login-submit", &[])),
        "تسجيل الدخول"
    );
    assert_eq!(
        in_language("qaa", || text("auth-login-submit", &[])),
        "Sign in",
        "a tag the admin does not have is written in English"
    );
}

#[test]
fn a_placeholder_is_filled_in_every_language() {
    for tag in ["en", "ar"] {
        let said = in_language(tag, || text("access-note-fields", &[("n", "9.9")]));
        assert!(
            said.contains("9.9") && !said.contains("$n"),
            "{tag}: {said}"
        );
    }
}

#[test]
fn a_key_nobody_has_is_the_key_and_a_message_a_language_lacks_is_english() {
    assert_eq!(
        in_language("ar", || text("no-such-key", &[])),
        "no-such-key"
    );
    let arabic = languages::catalogue("ar");
    assert!(arabic.is_some_and(|c| c.get("auth-login-title").is_some()));
}

#[test]
fn dates_and_numbers_use_the_browser_locale_when_it_speaks_the_language_and_the_language_when_not()
{
    assert_eq!(locale_for("en", "en-GB"), "en-GB");
    assert_eq!(locale_for("ar", "ar-EG"), "ar-EG");
    assert_eq!(locale_for("ar", "en-US"), "ar");
    assert_eq!(locale_for("ar", "de-DE"), "ar");
    assert_eq!(locale_for("ar", "AR-eg"), "AR-eg");
}

#[test]
fn the_sideways_arrows_turn_in_a_language_written_from_right_to_left_and_nothing_else_does() {
    assert_eq!(arrow_for_reader("ArrowLeft"), "ArrowLeft");
    assert!(!is_rtl());
    set_language("ar");
    assert!(is_rtl());
    assert_eq!(arrow_for_reader("ArrowLeft"), "ArrowRight");
    assert_eq!(arrow_for_reader("ArrowRight"), "ArrowLeft");
    for key in ["ArrowUp", "ArrowDown", "Enter", "Home"] {
        assert_eq!(arrow_for_reader(key), key);
    }
    set_language("en");
}

// Closest test: `a_placeholder_is_filled_in_every_language` fills one message in each language; it cannot show the plural form chosen
// for a count, which needs a count message and the numbers that pick each form (issue #238).
#[test]
fn a_count_is_written_in_the_plural_form_of_the_language() {
    let said = |tag: &str, n: u32| {
        in_language(tag, || {
            text("access-roles-members", &[("count", &n.to_string())])
        })
    };
    let arabic: Vec<String> = [0, 1, 2, 3, 11, 100]
        .iter()
        .map(|n| said("ar", *n))
        .collect();
    assert_eq!(
        arabic,
        [
            "لا أعضاء",
            "عضو واحد",
            "عضوان",
            "3 أعضاء",
            "11 عضوًا",
            "100 عضو"
        ],
        "zero, one, two, few, many and other read differently"
    );
    assert_eq!(said("en", 1), "1 member");
    assert_eq!(said("en", 0), "0 members");
    assert_eq!(said("en", 3), "3 members");
    // The count of a message with another name for the number (`all`) and with nouns is the same rule.
    let hits = |n: u32| in_language("ar", || text("search-hits-all", &[("all", &n.to_string())]));
    assert_eq!(
        (hits(2).as_str(), hits(14).as_str()),
        ("عنصران", "14 عنصرًا")
    );
    let delete = |tag: &str, n: u32| {
        in_language(tag, || {
            text(
                "items-content-delete-count",
                &[
                    ("count", &n.to_string()),
                    ("noun", "post"),
                    ("nouns", "posts"),
                ],
            )
        })
    };
    assert_eq!(delete("en", 1), "Delete 1 post?");
    assert_eq!(delete("en", 4), "Delete 4 posts?");
}

// Closest test: `a_count_is_written_in_the_plural_form_of_the_language`; it is already at the length limit, so the list counts
// (the same rule, issue #238) are checked here: in Arabic 3 and 11 must not read alike.
#[test]
fn the_count_under_a_list_reads_differently_for_few_and_many_in_arabic() {
    let under_list = |tag: &str, n: u32| {
        in_language(tag, || {
            text(
                "components-data-table-count",
                &[
                    ("count", &n.to_string()),
                    ("noun", "عنصر"),
                    ("nouns", "عناصر"),
                ],
            )
        })
    };
    assert_eq!(under_list("ar", 1), "عنصر واحد");
    assert_eq!(under_list("ar", 3), "3 عناصر", "few: the plural noun");
    assert_eq!(under_list("ar", 11), "11 من عناصر", "many reads unlike few");
    assert_eq!(under_list("ar", 2), "2 من عناصر");
    assert_ne!(under_list("ar", 3), under_list("ar", 11));
}

// Closest test: `a_count_is_written_in_the_plural_form_of_the_language` checks the words of one message; this one checks that no count
// message of any language is left without a form for some number (a brace, a key or nothing shown).
#[test]
fn every_count_message_gives_text_for_every_count_in_every_language() {
    let keys = [
        ("access-roles-members", "count"),
        ("auth-tokens-revoked", "count"),
        ("formats-related-items", "count"),
        ("items-item-unsaved", "count"),
        ("jobs-table-cancelled", "count"),
        ("jobs-table-queued-again", "count"),
        ("model-loss-fields-removed", "count"),
        ("model-loss-items-deleted", "count"),
        ("model-model-choices-count", "count"),
        ("users-users-deleted", "count"),
        ("search-hits-all", "all"),
        ("components-data-table-count", "count"),
    ];
    for language in languages::all() {
        for (key, name) in keys {
            for n in [0u32, 1, 2, 3, 5, 10, 11, 25, 99, 100, 101, 102, 1000] {
                let said = in_language(&language.tag, || {
                    text(
                        key,
                        &[(name, &n.to_string()), ("noun", "item"), ("nouns", "items")],
                    )
                });
                assert!(
                    !said.is_empty() && !said.contains(['{', '}', '$']) && said != key,
                    "{} {key} {n}: {said:?}",
                    language.tag
                );
            }
        }
    }
}

// Closest test: `the_admin_is_in_english_until_a_language_is_set_and_a_language_it_has_not_is_english`; the names are the fallback of a date
// the browser cannot write, and need the day, the hint and the name tables of each language.
#[test]
fn month_weekday_and_hint_words_come_from_the_language_of_the_admin() {
    let names = |tag: &str| {
        in_language(tag, || {
            (
                names::month(11, true),
                names::month(11, false),
                names::weekday(4, true),
                names::weekday(4, false),
                names::date_hint(['d', 'm', 'y'], '/'),
            )
        })
    };
    let owned = |a: (String, String, String, String, String)| [a.0, a.1, a.2, a.3, a.4];
    assert_eq!(
        owned(names("en")),
        ["November", "Nov", "Thursday", "Th", "dd/mm/yyyy"]
    );
    assert_eq!(
        owned(names("ar")),
        ["نوفمبر", "نوفمبر", "الخميس", "خميس", "يوم/شهر/سنة"]
    );
}

// The closest test is the one above (it reads names in each language); this one reads a value set apart inside a sentence (issue #1324).
#[test]
fn a_value_in_a_sentence_is_set_apart_in_arabic_but_not_in_english() {
    let value = |tag: &str| in_language(tag, || isolate("article"));
    assert_eq!(value("en"), "article");
    assert_eq!(value("ar"), "\u{2068}article\u{2069}");
    assert_eq!(in_language("ar", || isolate("")), "");
    // Several names are a list, each set apart on its own.
    let list = |tag: &str| in_language(tag, || isolate_each(&["Title", "Status"]));
    assert_eq!(list("en"), "Title, Status");
    assert_eq!(list("ar"), "\u{2068}Title\u{2069}, \u{2068}Status\u{2069}");
}
