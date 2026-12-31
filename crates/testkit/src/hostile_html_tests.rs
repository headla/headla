//! The generator of hostile HTML repeats itself. No existing test is about a generator with a start number: the closest,
//! `the_sanitiser_holds_on_generated_input` of `headla-core`, draws other texts in every run, which is what a repeated failure cannot use.

use super::{generated, nested, TRICKS};
use std::collections::BTreeSet;

#[test]
fn the_same_start_number_gives_the_same_texts_and_another_one_gives_others() {
    let texts = generated(1514, 300);
    assert_eq!(texts.len(), 300);
    assert_eq!(generated(1514, 300), texts);
    assert_eq!(
        generated(1514, 10),
        texts[..10],
        "a shorter list is the beginning of a longer one"
    );
    assert_ne!(generated(1515, 300), texts);
    let different: BTreeSet<&String> = texts.iter().collect();
    assert!(
        different.len() > 280,
        "only {} different texts",
        different.len()
    );
}

#[test]
fn every_second_text_is_a_known_trick_with_a_piece_in_it() {
    for (n, text) in generated(7, 40).iter().enumerate().skip(1).step_by(2) {
        let made_of = |trick: &str| {
            let (t, all): (Vec<char>, Vec<char>) =
                (trick.chars().collect(), text.chars().collect());
            let same = t.iter().zip(&all).take_while(|(a, b)| a == b).count();
            all.len() > t.len() && all.ends_with(&t[same..])
        };
        assert!(
            TRICKS.iter().any(|(trick, _)| made_of(trick)),
            "text {n}: {text:?}"
        );
    }
}

/// Closest existing test: `every_second_text_is_a_known_trick_with_a_piece_in_it`, which is about the other generator.
#[test]
fn every_element_stands_in_every_other_one() {
    let texts = nested(&["p", "li"]);
    assert_eq!(
        texts,
        [
            ("p", "p", "<p>one<p>two<p>three".to_string()),
            ("p", "li", "<p>one<li>two<p>three".to_string()),
            ("li", "p", "<li>one<p>two<li>three".to_string()),
            ("li", "li", "<li>one<li>two<li>three".to_string()),
        ]
    );
}
