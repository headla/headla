//! The tests of `draft`.

use super::*;
use crate::api::fake;
use crate::components::{attributes, press, press_then};
use serde_json::json;

fn info() -> CollectionInfo {
    CollectionInfo::of_text("posts", &["title", "slug"])
}

#[test]
fn the_fields_of_a_draft_are_put_into_the_form_and_the_rest_stays() {
    let form = HashMap::from([
        ("title".to_string(), "Live".to_string()),
        ("slug".to_string(), "live".to_string()),
    ]);
    let merged = with_draft(&info(), &form, &json!({"title": "Soon", "unknown": "x"}));
    assert_eq!(merged["title"], "Soon");
    assert_eq!(merged["slug"], "live");
    assert!(!merged.contains_key("unknown"));
}

#[test]
fn the_fields_of_a_draft_are_named() {
    let d = Draft {
        data: json!({"title": 1, "views": 2}),
        ..Draft::default()
    };
    // Issue #1417: a field is named by its label, as the versions beside it name it; a key the schema lacks is read as words.
    assert_eq!(fields_of(&d, Some(&info())), "Title, Views");
    assert_eq!(fields_of(&d, None), "Title, Views");
    assert_eq!(fields_of(&Draft::default(), None), "");
    let mut labelled = info();
    labelled.fields[0].label = "Headline".into();
    assert_eq!(fields_of(&d, Some(&labelled)), "Headline, Views");
    let said = |fields: &str| about("Ann".into(), fields.into());
    assert_eq!(said("Title"), ["Saved by: Ann.", "Changes: Title."]);
    assert_eq!(said(""), ["Saved by: Ann."]);
    assert_eq!(about(String::new(), "Title".into()), ["Changes: Title."]);
}

// Closest test: `a_message_said_once_is_not_shown_again_while_it_is_on_screen` in `toasts`, about any message; this is about what a refused
// publish says beside the notice (issue #1853).
#[test]
fn a_publish_of_a_changed_draft_is_refused_in_one_message() {
    AppState::in_test_scope(|st| {
        say_refused(st, DRAFT_CHANGED.into());
        say_changed(st);
        say_refused(st, "Network error: offline".into());
        let toasts = st.toasts.peek();
        let said: Vec<_> = toasts.iter().map(|t| (t.text.as_str(), t.error)).collect();
        let changed = t!("items-draft-load-first");
        let want = [(changed.as_str(), true), ("Network error: offline", true)];
        assert_eq!(said, want);
    });
}

// Closest test: `the_fields_of_a_draft_are_named` above, whose draft names no person; what the notice says of the fields stays its own.
#[test]
fn who_saved_a_draft_is_named_as_the_list_of_people_names_them() {
    let known = User {
        id: "u1".into(),
        email: Some("a@b.c".into()),
        ..User::default()
    };
    let unread = User {
        id: "u2".into(),
        ..User::default()
    };
    let people = [known, unread];
    let by = |people: &[User], user: Option<&str>| {
        let draft = Draft {
            user: user.map(String::from),
            ..Draft::default()
        };
        saved_by(people, &draft)
    };
    assert_eq!(by(&people, Some("u1")), "a@b.c");
    assert_eq!(by(&people, Some("u2")), "Someone you cannot see");
    // Issue #1936: a code names nobody.
    let gone = by(&people, Some("gone"));
    assert_eq!(gone, "Someone you cannot see", "not in the list");
    assert_eq!(by(&people, None), "");
    // Issue #1957: the reader may read nobody.
    assert_eq!(by(&[], Some("u1")), "Someone you cannot see");
}

/// The buttons of a draft of the item 1 in its version 4, while the names of its links are read (`READING`) or once they are there.
fn buttons<const READING: bool>() -> Element {
    use_context_provider(AppState::for_test);
    let ed = super::super::use_editing(Some(Key::Number(1)));
    let draft = Draft {
        version: 4,
        ..Draft::default()
    };
    rsx! { DraftActions { info: info(), ed, id: Key::Number(1), draft, changed: None, reading: READING } }
}

// Closest test: `the_form_waits_for_a_changed_draft_and_for_the_names_of_its_links` in `schedule_form`, about the other button (issue #1936).
#[test]
fn publish_waits_while_the_names_of_the_links_are_read() {
    let waits = |app| attributes(app, "aria-disabled");
    assert_eq!(waits(buttons::<true>), ["true"]);
    assert_eq!(waits(buttons::<false>), ["false"]);
    fake::asked();
    fake::answer(500, json!({"detail": "Not now."}));
    assert!(press(buttons::<true>, 1));
    assert!(fake::asked().is_empty());
}

// Closest test: the one above, whose press sends nothing. The answer stays on its way: what the page says of it needs a browser's timer.
#[test]
fn publish_asks_for_the_version_that_the_notice_shows() {
    fake::asked();
    fake::answer_held(200, json!({"data": {}}));
    assert!(press_then(buttons::<false>, 1, || ()).is_some());
    let asked: Vec<_> = fake::asked()
        .into_iter()
        .map(|a| (a.path, a.body))
        .collect();
    let version = Some(json!({"version": 4}));
    assert_eq!(asked, [("/items/posts/1/publish".to_string(), version)]);
}
