//! Tests of the slider arithmetic and its keys.

use super::*;

#[test]
fn a_value_sits_at_its_fraction_of_the_track() {
    assert_eq!(fraction(0.0, 0.0, 100.0), 0.0);
    assert_eq!(fraction(25.0, 0.0, 100.0), 0.25);
    assert_eq!(fraction(150.0, 0.0, 100.0), 1.0);
    assert_eq!(fraction(5.0, 5.0, 5.0), 0.0);
}

#[test]
fn a_position_gives_a_value_on_the_step_grid() {
    assert_eq!(value_at(0.5, 0.0, 100.0, 1.0), 50.0);
    assert_eq!(value_at(0.333, 0.0, 100.0, 5.0), 35.0);
    assert_eq!(value_at(1.5, 0.0, 10.0, 1.0), 10.0);
    assert_eq!(value_at(-1.0, 0.0, 10.0, 1.0), 0.0);
    assert_eq!(value_at(0.5, 10.0, 20.0, 2.0), 16.0);
    assert_eq!(value_at(0.3, 0.0, 1.0, 0.1), 0.3);
}

#[test]
fn keys_change_the_value_as_the_slider_pattern_says() {
    let k = |v, key| key_value(v, key, 0.0, 100.0, 1.0);
    assert_eq!(k(10.0, "ArrowRight"), Some(11.0));
    assert_eq!(k(10.0, "ArrowUp"), Some(11.0));
    assert_eq!(k(10.0, "ArrowLeft"), Some(9.0));
    // In a right-to-left language the thumbs run from the right: the Left arrow is the way toward the larger value (issue #262).
    let rtl = |v, key| key_value(v, arrow_key(key, true), 0.0, 100.0, 1.0);
    assert_eq!(rtl(10.0, "ArrowLeft"), Some(11.0));
    assert_eq!(rtl(10.0, "ArrowRight"), Some(9.0));
    assert_eq!(arrow_key("ArrowUp", true), "ArrowUp");
    assert_eq!(k(10.0, "ArrowDown"), Some(9.0));
    assert_eq!(k(10.0, "Home"), Some(0.0));
    assert_eq!(k(10.0, "End"), Some(100.0));
    assert_eq!(k(10.0, "PageUp"), Some(20.0));
    assert_eq!(k(10.0, "PageDown"), Some(0.0));
    assert_eq!(k(100.0, "ArrowRight"), Some(100.0), "stops at the end");
    assert_eq!(k(10.0, "Tab"), None);
}

#[test]
fn a_click_moves_the_nearest_thumb() {
    assert_eq!(nearest(&[20.0], 90.0), 0);
    assert_eq!(nearest(&[20.0, 80.0], 30.0), 0);
    assert_eq!(nearest(&[20.0, 80.0], 70.0), 1);
    assert_eq!(
        nearest(&[50.0, 50.0], 90.0),
        1,
        "both together: above goes to the upper thumb"
    );
    assert_eq!(nearest(&[50.0, 50.0], 10.0), 0);
}

#[test]
fn thumbs_never_cross() {
    assert_eq!(moved(&[20.0, 80.0], 0, 90.0), vec![80.0, 80.0]);
    assert_eq!(moved(&[20.0, 80.0], 1, 10.0), vec![20.0, 20.0]);
    assert_eq!(moved(&[20.0, 80.0], 0, 5.0), vec![5.0, 80.0]);
    assert_eq!(moved(&[20.0], 0, 7.0), vec![7.0]);
}

#[test]
fn a_dragged_thumb_follows_the_pointer_while_its_value_snaps() {
    // A 0 to 10 slider: the thumb is drawn where the pointer is, between the steps (issue #247).
    let (at, values) = follow(&[0.0], 0, 0.43, 0.0, 10.0, 1.0);
    assert!((at - 0.43).abs() < 1e-9, "drawn at {at}");
    assert_eq!(values, vec![4.0]);
    let (at, values) = follow(&[0.0], 0, 1.7, 0.0, 10.0, 1.0);
    assert_eq!((at, values), (1.0, vec![10.0]), "kept inside the track");
}

#[test]
fn a_dragged_thumb_stops_at_the_thumb_next_to_it() {
    let (at, values) = follow(&[20.0, 60.0], 0, 0.9, 0.0, 100.0, 5.0);
    assert!((at - 0.6).abs() < 1e-9, "drawn at {at}");
    assert_eq!(values, vec![60.0, 60.0]);
    let (at, values) = follow(&[20.0, 60.0], 1, 0.05, 0.0, 100.0, 5.0);
    assert!((at - 0.2).abs() < 1e-9, "drawn at {at}");
    assert_eq!(values, vec![20.0, 20.0]);
}

#[test]
fn a_typed_number_is_a_value_only_on_a_step_inside_the_range() {
    let read = |text, min, max, step| from_text(text, &slider_rule(min, max, step));
    assert_eq!(read("7", 0.0, 10.0, 1.0), Some(7.0));
    assert_eq!(read("100", 0.0, 100.0, 5.0), Some(100.0));
    assert_eq!(read("-5", -5.0, 100.0, 5.0), Some(-5.0));
    assert_eq!(read("0.3", 0.0, 1.0, 0.1), Some(0.3));
    assert_eq!(
        read("100", 0.0, 100.0, 30.0),
        Some(100.0),
        "the End key goes there too"
    );
    assert_eq!(read("7.4", 0.0, 10.0, 1.0), None, "not moved to 7");
    for wrong in ["42", "4", "250", "100.5", "-1"] {
        assert_eq!(read(wrong, 0.0, 100.0, 5.0), None, "{wrong} is not moved");
    }
    for text in ["4-2", "-", "1e1", "inf"] {
        assert_eq!(read(text, 0.0, 100.0, 5.0), None, "{text}");
    }
    assert_eq!(read("", 0.0, 10.0, 1.0), None);
    assert_eq!(read("ten", 0.0, 10.0, 1.0), None);
}

#[test]
fn a_value_is_written_for_the_number_box_without_a_trailing_zero() {
    assert_eq!(as_text(40.0), "40");
    assert_eq!(as_text(0.3), "0.3");
    assert_eq!(as_text(-2.5), "-2.5");
}

// The closest test is `a_typed_number_is_a_value_only_on_a_step_inside_the_range` (it asks the rule about typed numbers); this one asks
// it about every number the slider's own arithmetic makes, whatever the step.
#[test]
fn every_value_the_slider_makes_is_taken_by_its_own_rule() {
    let third = 1.0 / 3.0;
    let table = [
        (0.0, 10.0, 1.0),
        (0.0, 1.0, third),
        (0.0, 1.0, 0.333_333_333_333_333_3),
        (0.0, 1.0, 0.1),
        (-5.0, 100.0, 5.0),
        (0.5, 9.5, 1.0),
        (0.0, 100.0, 30.0),
        (0.1, 0.9, 0.2),
        (0.0, 1.0, 0.07),
        (0.333_333_333_333_333_3, 1.0, 0.1),
    ];
    for (min, max, step) in table {
        let rule = slider_rule(min, max, step);
        for i in 0..=200 {
            let v = value_at(f64::from(i) / 200.0, min, max, step);
            assert!(
                rule.takes(&as_text(v)),
                "{min} to {max} by {step}: {v} from position {i}"
            );
            for key in ["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"] {
                let k = key_value(v, key, min, max, step).unwrap_or(v);
                assert!(
                    rule.takes(&as_text(k)),
                    "{min} to {max} by {step}: {key} from {v} gives {k}"
                );
                // The box beside the track has its own keys: they must give values of the same rule.
                let typed = rule.key_value(&as_text(v), key, &step_text(step));
                assert!(
                    typed.as_deref().is_none_or(|t| rule.takes(t)),
                    "{min} to {max} by {step}: {key} in the box from {v} gives {typed:?}"
                );
            }
        }
    }
}

// The closest test is `a_position_gives_a_value_on_the_step_grid`; this one adds the end of the track for a step that is not exact.
#[test]
fn the_last_step_of_an_inexact_step_lands_on_the_end() {
    let third = 1.0 / 3.0;
    assert_eq!(value_at(1.0, 0.0, 1.0, third), 1.0);
    assert_eq!(
        key_value(2.0 * third, "ArrowUp", 0.0, 1.0, third),
        Some(1.0)
    );
    assert_eq!(
        snap(0.4, 0.0, 1.0, third),
        0.333_333_333,
        "not near the end"
    );
}

// The closest test is `the_last_step_of_an_inexact_step_lands_on_the_end`; it covers the slack at the end of a short track, this one a
// track of a million steps where a fixed share of the range would swallow a real last step.
#[test]
fn a_real_last_step_is_not_swallowed_on_a_very_long_track() {
    let (min, max) = (0.0, 1_000_000.5);
    assert_eq!(snap(1_000_000.0, min, max, 1.0), 1_000_000.0);
    assert_eq!(
        key_value(max, "ArrowDown", min, max, 1.0),
        Some(1_000_000.0)
    );
    assert_eq!(snap(1_000_000.5, min, max, 1.0), max, "the end itself");
}
