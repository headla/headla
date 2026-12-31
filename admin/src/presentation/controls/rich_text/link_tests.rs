//! Tests of the link form's rules: what it makes from what was typed, what it shows when it opens, and the markup a link is put
//! in the text with (`platform::links`, issue #431: one undoable edit that keeps the formatting of the words it links).

use super::*;
use crate::platform::links::{keeps_words, markup};

fn link(href: &str, text: &str, new_tab: bool) -> Link {
    Link { href: href.into(), text: text.into(), new_tab }
}

#[test]
fn a_link_needs_an_address_that_may_be_a_link() {
    assert_eq!(draft("https://example.com/page", "Docs", false), Some(link("https://example.com/page", "Docs", false)));
    for bad in ["", "   ", "javascript:alert(1)", "/relative", "https://a b.example"] {
        assert_eq!(draft(bad, "Docs", false), None, "{bad:?}");
    }
}

#[test]
fn the_words_of_a_link_default_to_its_address_and_are_trimmed() {
    let made = draft("  mailto:ann@example.com ", "   ", false).expect("a mail link");
    assert_eq!(made.href, "mailto:ann@example.com");
    assert_eq!(made.text, "mailto:ann@example.com");
    assert_eq!(draft("https://example.com", "  Home  ", false).map(|d| d.text), Some("Home".into()));
}

#[test]
fn the_form_of_a_new_link_holds_the_selected_words() {
    let form = form_for(None, "  Read this  ");
    assert_eq!(form, LinkForm { link: link("", "Read this", false), editing: false });
}

#[test]
fn the_form_of_an_existing_link_holds_its_address_and_words() {
    let found = Some(link("https://example.com", "Home", true));
    assert_eq!(form_for(found, "ignored"), LinkForm { link: link("https://example.com", "Home", true), editing: true });
}

#[test]
fn a_link_opens_in_a_new_tab_only_when_asked() {
    assert_eq!(draft("https://example.com", "Home", true).map(|d| d.new_tab), Some(true));
    assert_eq!(draft("https://example.com", "Home", false).map(|d| d.new_tab), Some(false));
}

#[test]
fn the_markup_of_a_link_escapes_its_address_and_words() {
    assert_eq!(
        markup(&link("https://example.com/?a=1&b=\"2\"", "<Tom & Jerry>", false), None),
        "<a href=\"https://example.com/?a=1&amp;b=&quot;2&quot;\" rel=\"noopener noreferrer\">&lt;Tom &amp; Jerry&gt;</a>"
    );
}

#[test]
fn the_markup_of_a_link_keeps_the_formatted_words_it_is_given_and_its_target() {
    assert_eq!(
        markup(&link("https://example.com", "world", true), Some("<b>world</b>")),
        "<a href=\"https://example.com\" rel=\"noopener noreferrer\" target=\"_blank\"><b>world</b></a>"
    );
}

#[test]
fn the_formatted_words_are_kept_only_while_the_words_are_unchanged() {
    assert!(keeps_words("Hello world", "  Hello world "));
    assert!(!keeps_words("Hello there", "Hello world"));
    // Nothing was selected: there are no words to keep, the typed ones are written.
    assert!(!keeps_words("https://example.com", ""));
}
