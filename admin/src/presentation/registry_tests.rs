//! Tests that the views of the admin are the ones the core describes: the same ids, in the same
//! order, an entry for everything the server accepts, the controls that need the whole width, the
//! samples of the preview, and what an unknown id falls back to.

use super::{controls, formats};
use crate::app::state::FieldInfo;
use headla_core::presentation as core;
use serde_json::json;

#[test]
fn the_views_of_the_admin_are_the_ids_of_the_core_in_the_same_order() {
    let mine: Vec<&str> = controls::shared().ids().collect();
    let theirs: Vec<&str> = core::controls::shared().ids().collect();
    // The admin lists its views by id (the core lists them for a person, by its order).
    let mut sorted = theirs.clone();
    sorted.sort_unstable();
    assert_eq!(mine, sorted);
    let mine: Vec<&str> = formats::shared().ids().collect();
    let theirs: Vec<&str> = core::formats::shared().ids().collect();
    let mut sorted = theirs.clone();
    sorted.sort_unstable();
    assert_eq!(mine, sorted);
    // The user-name format came with issue #393.
    assert_eq!((mine.len(), theirs.len()), (13, 13));
    assert!(controls::shared().duplicate_ids().is_empty());
    assert!(formats::shared().duplicate_ids().is_empty());
}

#[test]
fn an_id_that_is_not_known_is_drawn_like_the_default_text_and_plain() {
    assert_eq!(controls::view("nope").id(), "text");
    assert_eq!(formats::view("nope").id(), "plain");
    assert_eq!(controls::view("tags").id(), "tags");
    assert_eq!(formats::view("badge").id(), "badge");
}

#[test]
fn the_controls_that_need_the_whole_width_are_the_ones_that_say_so() {
    let wide: Vec<&str> = controls::shared()
        .all()
        .iter()
        .filter(|c| c.wide())
        .map(|c| c.id())
        .collect();
    assert_eq!(wide, ["code", "long-text", "markdown", "rich-text"]);
    assert!(controls::is_wide("markdown") && !controls::is_wide("text") && !controls::is_wide("x"));
    // Issue #432: only the user control says its field holds the id of a person (the owner picker of the Access panel offers it).
    let people: Vec<&str> = controls::shared()
        .all()
        .iter()
        .filter(|c| c.holds_person())
        .map(|c| c.id())
        .collect();
    assert_eq!(people, ["user"]);
}

#[test]
fn a_control_gives_the_sample_of_the_preview_when_the_type_has_none_of_its_own() {
    let field = |kind: &str, control: &str| FieldInfo {
        kind: kind.into(),
        control: control.into(),
        ..FieldInfo::default()
    };
    let sample = |kind: &str, control: &str| controls::view(control).sample(&field(kind, control));
    assert_eq!(sample("string", "color"), Some(json!("#0e9f8e")));
    assert_eq!(sample("json", "tags"), Some(json!(["first", "second"])));
    assert_eq!(
        sample("json", "checkboxes"),
        Some(json!(["first", "second"]))
    );
    assert_eq!(
        sample("json", "dropdown-multiple"),
        Some(json!(["first", "second"]))
    );
    assert_eq!(sample("json", "code"), None);
    assert_eq!(sample("string", "text"), None);
    // A slider gives the middle of its range (0 to 100 when none is set), so the preview does not show 1840 on a scale.
    assert_eq!(sample("integer", "slider"), Some(json!(50)));
    assert_eq!(sample("string", "slider"), None);
}

#[test]
fn every_entry_has_a_gallery_entry_that_shows_its_own_control_or_format() {
    use crate::features::model::form_text;
    let mut names = std::collections::BTreeSet::new();
    for id in core::controls::shared().ids() {
        let g = controls::view(id).gallery();
        assert_eq!(g.field.control, id);
        assert!(
            !g.value.is_null() && !form_text(&g.field, &g.value).is_empty(),
            "{id}"
        );
        assert!(
            names.insert(g.field.field.clone()),
            "{id}: two demos share a field name"
        );
    }
    for id in core::formats::shared().ids() {
        let g = formats::view(id).gallery();
        assert_eq!(g.field.format, id);
        assert!(!g.value.is_null(), "{id}");
        assert!(
            names.insert(g.field.field.clone()),
            "{id}: two demos share a field name"
        );
    }
    // Issue #393 added the user control and the user-name format.
    assert_eq!(names.len(), 38);
}

#[test]
fn the_kind_of_each_gallery_field_is_one_the_core_lets_its_control_edit() {
    use headla_core::FieldType;
    for id in core::controls::shared().ids() {
        let g = controls::view(id).gallery();
        let kind = FieldType::from_api(&g.field.kind);
        let spec = core::controls::shared().get(id);
        assert!(
            kind.zip(spec).is_some_and(|(k, c)| c.types().contains(&k)),
            "{id}: {}",
            g.field.kind
        );
    }
    for id in core::formats::shared().ids() {
        let g = formats::view(id).gallery();
        let kind = FieldType::from_api(&g.field.kind);
        let spec = core::formats::shared().get(id);
        assert!(
            kind.zip(spec).is_some_and(|(k, f)| f.types().contains(&k)),
            "{id}: {}",
            g.field.kind
        );
    }
}
