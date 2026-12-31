//! The tests of `draft_links`: what the list of a draft calls the items it links to.

use super::super::draft_values::DraftValues;
use super::*;
use crate::api::fake;
use crate::components::press_then;
use serde_json::{json, Value};

/// The list of a draft that holds `data`, after a button that does nothing.
#[component]
pub fn List(info: CollectionInfo, data: Value) -> Element {
    let draft = Draft {
        data,
        ..Draft::default()
    };
    let names = use_link_names(&info, Some(&draft));
    rsx! {
        button { onclick: |_| () }
        DraftValues { info, draft, names, testid: "draft-values" }
    }
}

/// A list whose field "Author" links to the item `9` of a collection with names.
fn linked() -> Element {
    let mut st = use_context_provider(AppState::for_test);
    use_hook(|| {
        let mut people = CollectionInfo::of_text("people", &["name"]);
        people.title_field = Some("name".into());
        let collections = vec![people];
        st.schema.set(Some(Schema {
            collections,
            ..Schema::default()
        }));
    });
    let author = FieldInfo {
        related: Some("people".into()),
        ..FieldInfo::of_kinds("author", "m2o", &[])
    };
    let info = CollectionInfo {
        fields: vec![author],
        ..CollectionInfo::default()
    };
    rsx! { List { info, data: json!({"author": 9}) } }
}

/// What the list says of its link once the server gave these answers, and what it was asked.
fn link_after(answers: &[(u16, Value)]) -> (Vec<String>, Vec<String>) {
    fake::asked();
    for (status, body) in answers {
        fake::answer(*status, body.clone());
    }
    let (after, ()) = press_then(linked, 0, || ()).expect("the button answers a click");
    let asked = fake::asked().into_iter().map(|a| a.path).collect();
    (after.texts, asked)
}

// Closest test: `the_labels_of_linked_items_are_asked_for_only_where_the_draft_holds_a_link` in `draft_values`, about what is asked for; these are about what is said of
// the linked item, so that it is told apart from every other one (issue #1936).
#[test]
fn a_linked_item_is_named_and_one_that_is_not_offered_is_looked_up_by_its_key() {
    let offered = |items: Value| (200, json!({ "data": items }));
    let names = |answers: &[(u16, Value)]| link_after(answers).0;
    let listed = offered(json!([{"id": 9, "name": "Zoe"}]));
    assert_eq!(names(&[listed]), ["Zoe"]);
    let twice = offered(json!([{"id": 8, "name": "Zoe"}, {"id": 9, "name": "Zoe"}]));
    assert_eq!(names(&[twice]), ["Zoe (#9)"]);
    let others = offered(json!([{"id": 1, "name": "Ann"}]));
    let answers = [others.clone(), offered(json!([{"id": 9, "name": "Zoe"}]))];
    let (said, asked) = link_after(&answers);
    assert_eq!(said, ["Zoe (#9)"], "another one may have the name too");
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[1].starts_with("/items/people?limit=1&"), "{asked:?}");
    let untitled = offered(json!([{"id": 9}]));
    assert_eq!(names(&[others.clone(), untitled]), ["#9"]);
    let unseen = names(&[others, offered(json!([]))]);
    assert_eq!(unseen, ["An item you cannot see (#9)"]);
}

#[test]
fn a_linked_item_whose_name_could_not_be_read_is_said_to_be_so() {
    let refused = (500, json!({"detail": "Not now."}));
    let want = ["Linked item #9: its name could not be loaded"];
    assert_eq!(link_after(std::slice::from_ref(&refused)).0, want);
    let others = (200, json!({"data": [{"id": 1, "name": "Ann"}]}));
    assert_eq!(link_after(&[others, refused]).0, want);
}
