//! Tests of a change to a collection of one item (issue #1015). The closest test is
//! `a_collection_gets_a_folder_and_a_place_in_the_sidebar_and_both_are_checked` in `patch_tests.rs`; that file is at its 300-line limit.

use super::*;

/// The field at which the change is refused, or the collection after it.
fn changed(c: &Collection, p: CollectionPatch) -> Result<Collection, String> {
    apply_collection(c, &p).map_err(|e| {
        let list = e.field_errors();
        list.first().map(|f| f.field.clone()).unwrap_or_default()
    })
}

fn collection(id_type: &str, is_single: bool) -> Collection {
    Collection {
        id_type: id_type.into(),
        is_single,
        ..Default::default()
    }
}

fn single(on: bool) -> CollectionPatch {
    CollectionPatch {
        is_single: Some(on),
        ..Default::default()
    }
}

#[test]
fn a_collection_with_typed_keys_does_not_become_a_single_item() {
    let refused = changed(&collection("text", false), single(true)).err();
    assert_eq!(refused.as_deref(), Some("is_single"));
    assert!(changed(&collection("text", false), single(false)).is_ok());
    for generated in ["number", "uuid4", "uuid7"] {
        let made = changed(&collection(generated, false), single(true));
        assert_eq!(made.map(|c| c.is_single), Ok(true), "{generated}");
    }
}

// The closest test is `a_collection_with_typed_keys_does_not_become_a_single_item`: it changes the switch of a collection with typed
// keys; here the ID type of a single item changes, which another rule (`id_types::switched`) also refuses (issue #1089).
#[test]
fn a_single_item_does_not_get_typed_keys_and_the_answer_names_the_switch() {
    let to = |id_type: &str, is_single: Option<bool>| CollectionPatch {
        id_type: Some(id_type.into()),
        is_single,
        ..Default::default()
    };
    for generated in ["number", "uuid4", "uuid7"] {
        for typed in ["text", " text "] {
            let refused = changed(&collection(generated, true), to(typed, None)).err();
            assert_eq!(refused.as_deref(), Some("is_single"), "{generated}");
        }
        let both = changed(&collection(generated, false), to("text", Some(true))).err();
        assert_eq!(both.as_deref(), Some("is_single"), "{generated}, both");
        // A collection of many is refused for its keys, not for the switch.
        let many = changed(&collection(generated, true), to("text", Some(false))).err();
        assert_eq!(many.as_deref(), Some(""), "{generated}, many");
    }
    let switched = changed(&collection("uuid4", true), to("uuid7", None));
    assert_eq!(switched.map(|c| c.id_type).as_deref(), Ok("uuid7"));
}

#[test]
fn one_made_before_the_rule_can_be_renamed_and_put_right() {
    let before = collection("text", true);
    let label = CollectionPatch {
        label: Some("Codes".into()),
        ..Default::default()
    };
    assert!(changed(&before, label).is_ok(), "its label can change");
    let righted = changed(&before, single(false));
    assert_eq!(righted.map(|c| c.is_single), Ok(false));
    let typed = CollectionPatch {
        id_type: Some("text".into()),
        ..Default::default()
    };
    let refused = changed(&before, typed).err();
    assert_eq!(refused.as_deref(), Some("is_single"), "named again");
}
