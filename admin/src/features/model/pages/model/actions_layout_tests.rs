//! What a field dialog sends and reads of the layout of a field (issue #284).

use super::tests::draft;
use super::*;
use serde_json::json;

// The closest test is `the_place_of_a_field_is_sent_only_when_it_is_not_the_one_of_its_control`
// (`actions_tests.rs`); it cannot be extended, because the place
// has the default of the control and the layout (width, heading, fold) has none: nothing chosen is null, and a fold needs a heading
// (issue #284).
#[test]
fn the_width_the_heading_and_the_fold_of_a_field_are_sent_and_read_back_and_nothing_chosen_clears_them(
) {
    use crate::app::state::FieldInfo;
    use headla_core::Width;
    let laid = FieldDraft {
        width: Some(Width::Half),
        section: "  Contact ".into(),
        collapsible: true,
        ..draft("string")
    };
    let set = field_body(&laid, json!(null)).meta.set;
    assert_eq!(set.width, Some(Some("half".into())));
    assert_eq!(set.section, Some(Some("Contact".into())), "trimmed");
    assert_eq!(set.collapsible, Some(true));
    // Nothing chosen sends null, so a layout stored earlier is cleared; a fold with no heading is not sent.
    let none = field_body(&draft("string"), json!(null)).meta.set;
    assert_eq!(
        (none.width, none.section, none.collapsible),
        (Some(None), Some(None), Some(false))
    );
    let blank = FieldDraft {
        section: "   ".into(),
        collapsible: true,
        ..draft("string")
    };
    let set = field_body(&blank, json!(null)).meta.set;
    assert_eq!((set.section, set.collapsible), (Some(None), Some(false)));
    // The draft of a field that has a layout shows it.
    let field = FieldInfo {
        field: "email".into(),
        kind: "string".into(),
        width: Some(Width::Full),
        section: Some("Contact".into()),
        collapsible: true,
        ..FieldInfo::default()
    };
    let d = FieldDraft::editing(&field);
    assert_eq!(
        (d.width, d.section.as_str(), d.collapsible),
        (Some(Width::Full), "Contact", true)
    );
}

// The closest test, `the_width_the_heading_and_the_fold_of_a_field_are_sent_and_read_back_and_nothing_chosen_clears_them` above, sends all of
// a field of the project; this is a field every file has, of which a change names the words and the look only (issue #1522).
#[test]
fn a_change_of_a_field_every_file_has_sends_its_words_and_its_look_only() {
    let d = FieldDraft {
        editing: Some("title".into()),
        name: "title".into(),
        label: "Name".into(),
        help_text: "What people read".into(),
        section: "Facts".into(),
        ..draft("string")
    };
    let sent = json!(field_change("files", &d, json!("x")));
    let wanted = json!({"meta": {
        "label": "Name", "help_text": "What people read", "control": "dropdown", "control_options": {},
        "place": null, "width": null,
    }});
    assert_eq!(sent, wanted);
    let own = field_change("posts", &d, json!("x"));
    assert!(own.schema.is_some() && own.meta.required.is_some());
    // A new field is the project's own, whatever its name.
    let new = FieldDraft { editing: None, ..d };
    assert!(field_change("files", &new, json!("x")).schema.is_some());
}
