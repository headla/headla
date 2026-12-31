//! The second line of a field on a phone: its type and options, in one case.

use super::super::field_options::{options_text, phone_line};
use crate::app::state::FieldInfo;

fn field(required: bool, hidden: bool, kinds: &[&str]) -> FieldInfo {
    FieldInfo {
        required,
        hidden,
        kinds: kinds.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

// The closest test is `actions_tests` (what a field dialog sends); it has no list line, so the wording of the line is tested here.
// The options come from `options_text`, as the row builds them: a field with two flags and a kind must start every option with a capital.
#[test]
fn the_phone_line_starts_every_option_with_a_capital() {
    let options = options_text(&field(true, true, &["date-created"]));
    assert_eq!(options, "Required, Hidden, Set when created");
    assert_eq!(
        phone_line(false, "Date & time", &options, ""),
        "Date & time · Required, Hidden, Set when created"
    );
    assert_eq!(options_text(&field(false, true, &[])), "Hidden");
    assert_eq!(phone_line(false, "Text", "", ""), "Text");
    assert_eq!(
        phone_line(
            true,
            "Item ID",
            &options_text(&field(true, false, &[])),
            "Time-ordered code"
        ),
        "Required · Time-ordered code"
    );
}
