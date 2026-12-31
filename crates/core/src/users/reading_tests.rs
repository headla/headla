//! Tests of the reading choice (issue #269): the sizes, the fonts and what a request may say.

use super::*;
use serde_json::json;

#[test]
fn the_sizes_grow_from_small_to_larger_around_the_default() {
    let all: Vec<u32> = TEXT_SIZES.iter().map(|(_, p)| *p).collect();
    assert_eq!(all, vec![90, 100, 115, 130]);
    assert_eq!(percent("default"), Some(100));
    assert_eq!(percent("larger"), Some(130));
    assert_eq!(percent("huge"), None);
}

#[test]
fn a_request_changes_what_it_names_and_keeps_the_rest() {
    let now = Reading::default();
    let big = now.changed(Some(&json!("larger")), None).unwrap();
    assert_eq!(
        (big.text_size.as_str(), big.font.as_str()),
        ("larger", "default")
    );
    let both = big.changed(None, Some(&json!("atkinson"))).unwrap();
    assert_eq!(big.with(None, Some("atkinson")), both);
    assert_eq!(both.with(Some("small"), None).font, "atkinson");
    assert_eq!(
        (both.text_size.as_str(), both.font.as_str()),
        ("larger", "atkinson")
    );
    assert_eq!(
        both.changed(Some(&json!("default")), Some(&json!("default")))
            .unwrap(),
        now
    );
}

#[test]
fn a_word_that_is_not_listed_is_a_problem_on_its_field() {
    let now = Reading::default();
    for bad in [
        json!("huge"),
        json!(""),
        json!(3),
        json!(null),
        json!("Larger"),
        json!("100%; x"),
    ] {
        let e = now.changed(Some(&bad), None).unwrap_err().to_string();
        assert!(e.contains("text size"), "{bad}: {e}");
        let e = now.changed(None, Some(&bad)).unwrap_err().to_string();
        assert!(e.contains("font"), "{bad}: {e}");
    }
}
