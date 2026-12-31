//! The measuring function is plain text sent to the browser: its parts are in place and the target size is the one
//! the issue names.

use super::*;

#[test]
fn a_phone_target_is_at_least_44_pixels() {
    assert_eq!(TOUCH, 44);
}

#[test]
fn the_script_measures_targets_only_when_asked() {
    assert!(script(true).contains("MIN = 44"));
    assert!(script(false).contains("MIN = 0"));
    assert!(!script(true).contains("__TOUCH__"));
}

#[test]
fn the_script_looks_for_sideways_scroll_cut_text_and_small_targets() {
    let js = script(true);
    for part in [
        "wider than the window",
        "drawn outside the window",
        "cuts its text off",
        "px tall",
        "px wide",
        "getComputedStyle(el, '::after')",
        "has its hit area cut off",
    ] {
        assert!(js.contains(part), "the script does not say: {part}");
    }
}

#[test]
fn the_script_is_one_expression_that_answers_with_a_list() {
    let js = script(false);
    assert!(js.starts_with("(() => {") && js.ends_with("})()"));
    assert!(js.contains("return [...new Set(out)]"));
}

#[test]
fn a_field_on_a_phone_has_text_of_at_least_16_pixels() {
    assert_eq!(FIELD_TEXT, 16);
    assert!(script(true).contains("TEXT = 16"));
    assert!(
        script(false).contains("TEXT = 0"),
        "a tablet is not measured for it"
    );
    assert!(!script(true).contains("__TEXT__"));
    assert!(script(true).contains("iOS zooms the page below"));
}

#[test]
fn the_script_measures_sliders_and_the_fit_of_a_dialog() {
    let js = script(true);
    for part in [
        "[role=slider]",
        "tall in a window of",
        "is below the window",
        ".modal-foot",
    ] {
        assert!(js.contains(part), "the script does not say: {part}");
    }
}
