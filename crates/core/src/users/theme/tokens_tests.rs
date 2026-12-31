//! The built-in themes read from the stylesheet, and the contrast check on them and on a broken theme.
//! A token that a pair names but the theme lacks, or cannot read, is listed by `unresolved`.

use super::*;

#[test]
fn the_two_built_in_themes_are_read_from_the_token_files() {
    let (light, dark) = (builtin(false), builtin(true));
    assert_eq!(light.get("--surface").map(String::as_str), Some("#ffffff"));
    assert_eq!(dark.get("--surface").map(String::as_str), Some("#0e131f"));
    assert_eq!(
        dark.get("--radius-md"),
        light.get("--radius-md"),
        "the dark tokens lie over the light ones"
    );
    assert!(!light.keys().any(|k| !k.starts_with("--")));
}

#[test]
fn both_built_in_themes_pass_every_pair_including_the_seven_to_one_ones() {
    for dark in [false, true] {
        let t = builtin(dark);
        assert_eq!(failures(&t, true), vec![], "dark: {dark}");
        // Not one of the pairs, which a custom theme is checked with too: there it is the dimmed text (issue #1155).
        let at = |name| colour(&t, name, (255.0, 255.0, 255.0));
        let words = at("--ink-disabled").zip(at("--surface"));
        assert!(
            words.is_some_and(|(ink, card)| ratio(ink, card) >= 4.5),
            "the words of a disabled box, dark: {dark}"
        );
    }
}

#[test]
fn a_pair_below_its_minimum_is_reported_with_the_ratio_it_has_and_the_one_it_needs() {
    let mut t = builtin(false);
    t.insert("--gray-9".into(), "#d0d0d0".into());
    let bad = failures(&t, false);
    let body = bad.iter().find(|f| f.what == "body text on a card");
    let f = body.map(|f| (f.foreground.as_str(), f.background.as_str(), f.needed));
    assert_eq!(f, Some(("--gray-9", "--surface", 4.5)));
    let message = body.map(Failure::message).unwrap_or_default();
    assert!(
        message.starts_with("body text on a card is 1.") && message.ends_with("and needs 4.5:1."),
        "{message}"
    );
}

#[test]
fn a_token_that_names_another_is_that_one_and_a_missing_one_is_nothing() {
    let t = builtin(false);
    let white = (255.0, 255.0, 255.0);
    assert_eq!(
        colour(&t, "--row-hover", white),
        colour(&t, "--gray-0", white)
    );
    assert_eq!(colour(&t, "--nope", white), None);
    assert_eq!(colour(&t, "#000", white), Some((0.0, 0.0, 0.0)));
}

#[test]
fn a_token_a_pair_names_that_is_missing_or_not_a_colour_is_unresolved() {
    for dark in [false, true] {
        assert_eq!(
            unresolved(&builtin(dark)),
            Vec::<String>::new(),
            "dark: {dark}"
        );
    }
    let mut t = builtin(false);
    t.remove("--gray-9");
    t.insert("--auth-bg".into(), "blue-ish".into());
    t.remove("--surface");
    // `--auth-text` is `var(--gray-9)`, so it goes with it.
    assert_eq!(
        unresolved(&t),
        vec!["--auth-bg", "--auth-text", "--gray-9", "--surface"]
    );
}
