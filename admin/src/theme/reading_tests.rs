//! Tests of the reading choice on the page: what the profile holds is read, and a word that is not listed is the default.

use super::*;
use headla_wire::users::Preferences;

fn wire(text_size: &str, font: &str) -> Preferences {
    Preferences {
        text_size: text_size.into(),
        font: font.into(),
        ..Default::default()
    }
}

#[test]
fn the_profile_is_read_and_a_word_that_is_not_listed_is_the_default() {
    let big = reading_of(&wire("larger", "atkinson"));
    assert_eq!(
        (big.text_size.as_str(), big.font.as_str()),
        ("larger", "atkinson")
    );
    // An answer from an older server has neither word (they read as empty text); a newer one may name a word this admin lacks.
    for bad in [wire("", ""), wire("huge", "comic"), wire("100%;}", "x\"y")] {
        assert_eq!(reading_of(&bad), Reading::default(), "{bad:?}");
    }
}

#[test]
fn the_copy_for_the_first_paint_holds_the_two_words() {
    let copy: serde_json::Value =
        serde_json::from_str(&copy_of(&reading_of(&wire("large", "default")))).unwrap_or_default();
    assert_eq!(copy, json!({"text_size": "large", "font": "default"}));
}
