//! The slug converter: the example of the issue, accents, symbols, the two forms (finished and typed), and that what it makes is a slug.

use super::*;

#[test]
fn the_example_of_the_issue_becomes_hello_world_unicode() {
    assert_eq!(slugify("Hello World! Ünïcode"), "hello-world-unicode");
    assert_eq!(
        slugify("getting-startedbg h bnjfjkbhvbfjvb 23b1gbhbgAVHVH."),
        "getting-startedbg-h-bnjfjkbhvbfjvb-23b1gbhbgavhvh"
    );
}

#[test]
fn accents_and_double_letters_are_written_plain() {
    assert_eq!(
        slugify("Crème brûlée à la façon de Zoë"),
        "creme-brulee-a-la-facon-de-zoe"
    );
    assert_eq!(
        slugify("Straße Æsir Œuvre Łódź Đà Nẵng Ørsted Þór"),
        "strasse-aesir-oeuvre-lodz-da-nang-orsted-thor"
    );
    assert_eq!(
        slugify("u\u{308}ber cafe\u{301}"),
        "uber-cafe",
        "an accent written as a mark after its letter"
    );
}

#[test]
fn spaces_and_symbols_are_one_hyphen_and_none_is_at_an_end() {
    assert_eq!(slugify("  --Hello,   World!!  "), "hello-world");
    assert_eq!(slugify("a_b.c/d\\e@f#g"), "a-b-c-d-e-f-g");
    assert_eq!(
        slugify("2026: the 1st (and last) year"),
        "2026-the-1st-and-last-year"
    );
    assert_eq!(slugify("!!!"), "");
    assert_eq!(slugify(""), "");
}

#[test]
fn letters_with_no_latin_form_separate_and_do_not_stay() {
    assert_eq!(slugify("Привет мир"), "");
    assert_eq!(slugify("news 新闻 today"), "news-today");
}

#[test]
fn typed_text_keeps_the_hyphen_that_ends_it_so_the_next_word_can_start() {
    assert_eq!(slugify_typing("Hello "), "hello-");
    assert_eq!(slugify_typing("Hello  !"), "hello-");
    assert_eq!(slugify_typing("-"), "", "no hyphen with nothing before it");
    assert_eq!(slugify_typing(" Hello"), "hello");
    // Typed one character at a time (each step is the box after the last), the text ends as the whole is made at once.
    let mut box_text = String::new();
    for c in "Hello World! Ünïcode".chars() {
        box_text.push(c);
        box_text = slugify_typing(&box_text);
    }
    assert_eq!(box_text, "hello-world-unicode");
    assert_eq!(
        slugify(&slugify_typing("Hello ")),
        "hello",
        "leaving the box takes the hyphen off"
    );
}

#[test]
fn what_it_makes_is_a_slug_and_making_it_again_changes_nothing() {
    for text in [
        "Hello World! Ünïcode",
        "  --x--  ",
        "A_B",
        "straße",
        "99 Luftballons",
        "",
        "-",
        "ÄÖÜ",
    ] {
        let slug = slugify(text);
        assert!(is_slug(&slug), "{text:?} gave {slug:?}");
        assert_eq!(slugify(&slug), slug);
    }
}

#[test]
fn the_pattern_wants_lower_case_letters_and_digits_in_groups_with_single_hyphens() {
    for ok in ["", "a", "getting-started", "2026-11-29", "a1-b2-c3"] {
        assert!(is_slug(ok), "{ok}");
    }
    for bad in [
        "Hello", "a b", "a_b", "-a", "a-", "a--b", "a.b", "ü", "a/b", "A",
    ] {
        assert!(!is_slug(bad), "{bad}");
    }
}
