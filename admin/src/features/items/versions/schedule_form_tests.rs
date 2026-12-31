//! The tests of `schedule_form`.

use super::*;
use crate::components::{attributes, drawn, press_then};

#[test]
fn a_time_and_a_way_make_the_request_and_anything_else_makes_none() {
    let publish = request("2030-06-01T09:00", "publish", Some(7)).unwrap();
    assert_eq!(
        (
            publish.run_at.as_str(),
            publish.action.as_str(),
            publish.changes,
            publish.draft_version
        ),
        ("2030-06-01T09:00:00Z", "publish", None, Some(7))
    );
    let off = request("2030-06-01T09:00", "unpublish:archived", Some(7)).unwrap();
    assert_eq!(
        (off.action.as_str(), off.changes, off.draft_version),
        ("change", Some(json!({"status": "archived"})), None)
    );
    for bad in [
        ("", "publish"),
        ("2030-06-01", "publish"),
        ("2030-06-01T09:00", "explode"),
        ("2030-06-01T09:00", "unpublish:"),
    ] {
        assert_eq!(request(bad.0, bad.1, None), None, "{bad:?}");
    }
}

// Closest test: `a_schedule_says_what_it_does_and_how_it_ended` in `schedule`, about one that is set; this is about the draft before it is.
#[test]
fn the_form_says_which_draft_would_be_published() {
    let info = CollectionInfo::of_text("posts", &["title"]);
    let draft = Draft {
        data: json!({"title": "Soon"}),
        updated_at: "2026-12-29T10:00:00Z".into(),
        ..Draft::default()
    };
    let said = draft_text(Some(&draft), &info);
    assert!(said.contains("2026") && said.contains("Title"), "{said}");
    // Issue #1884: nothing of it may be shown, so no list of fields is begun.
    let unread = Draft {
        data: json!({}),
        ..draft
    };
    let said = draft_text(Some(&unread), &info);
    assert_eq!(said, "The draft saved on 29 Dec 2026 at 10:00 UTC.");
    assert_eq!(draft_text(None, &info), "There is no draft to publish.");
}

fn version(version: i64) -> Draft {
    Draft {
        version,
        ..Draft::default()
    }
}

// Closest test: the one above, about what the form says; this is about whether it may set that publish now.
#[test]
fn a_draft_is_unseen_when_the_page_has_shown_another_one() {
    let (old, new) = (version(7), version(8));
    let seen = Seen::of(Some(old.clone()));
    assert_eq!(unseen(Some(&old), Some(&seen)), None);
    assert_eq!(unseen(Some(&new), Some(&seen)), Some(Change::Shown));
    let none = Seen::of(None);
    let first = unseen(Some(&version(1)), Some(&none));
    assert_eq!(first, Some(Change::Shown), "there was no draft before");
    assert_eq!(unseen(Some(&old), None), None, "no page shows a draft");
    assert_eq!(unseen(None, Some(&seen)), None, "the draft is gone");
}

// Closest test: the one above, where the panel has read what the page has (issue #1936).
#[test]
fn a_draft_from_before_the_one_the_page_shows_is_not_the_one_to_publish() {
    let (old, new) = (version(7), version(8));
    let seen = Seen::of(Some(new.clone()));
    let described = |draft: &Draft, seen| newest(Some(draft.clone()), seen);
    assert_eq!(described(&old, Some(&seen)), Some(new.clone()));
    assert_eq!(described(&version(9), Some(&seen)), Some(version(9)));
    assert_eq!(described(&old, None), Some(old.clone()), "no page");
    assert_eq!(newest(None, Some(&seen)), None, "the draft is gone");
}

// Closest test: `a_draft_is_unseen_when_the_page_has_shown_another_one`; the page hears of an unseen draft once, or the two would ask for it again and again.
#[test]
fn the_page_is_told_once_of_each_draft_it_has_not_shown() {
    let seen = Seen::of(Some(version(7)));
    let news = |found: i64, told| is_news(Some(&version(found)), Some(&seen), told);
    assert!(news(8, None));
    assert!(!news(8, Some(8)));
    assert!(news(9, Some(8)));
    assert!(!news(7, None));
}

/// The form in the panel, which has read the version 8 of a draft while the page has shown the version `SHOWN`, after a button that does nothing.
fn form<const SHOWN: i64>() -> Element {
    let mut st = use_context_provider(AppState::for_test);
    let draft = Draft {
        data: json!({"title": "Soon"}),
        ..version(8)
    };
    use_hook(|| st.seen_draft.set(Some(Seen::of(Some(version(SHOWN))))));
    let info = CollectionInfo::of_text("posts", &["title"]);
    rsx! {
        button { onclick: |_| () }
        ScheduleForm { info, id: Key::Number(1), draft }
    }
}

// Closest tests: the ones above, about what each part answers; these two are about the form that is made of them.
#[test]
fn the_form_shows_the_values_of_a_draft_only_when_the_page_has_shown_it() {
    let (known, other) = (drawn(form::<8>), drawn(form::<7>));
    let changed = Change::Shown.text();
    assert!(
        known.says("Soon") && !known.says(&changed),
        "{:?}",
        known.texts
    );
    assert!(
        other.says(&changed) && !other.says("Soon"),
        "{:?}",
        other.texts
    );
}

#[test]
fn a_draft_that_the_page_has_not_shown_makes_the_page_read_again_once() {
    let reads = |app| {
        let read = || consume_context::<AppState>().version.peek().to_owned();
        press_then(app, 0, read).map(|(_, read)| read)
    };
    assert_eq!(reads(form::<7>), Some(1));
    assert_eq!(reads(form::<8>), Some(0), "it is the one the page shows");
}

/// The form for a draft that the page has shown and that links to an item, whose name is still read.
fn form_of_a_link() -> Element {
    let mut st = use_context_provider(AppState::for_test);
    let draft = Draft {
        data: json!({"author": 9}),
        ..version(8)
    };
    use_hook(|| st.seen_draft.set(Some(Seen::of(Some(version(8))))));
    let info = CollectionInfo {
        fields: vec![FieldInfo::of_kinds("author", "m2o", &[])],
        ..CollectionInfo::default()
    };
    rsx! { ScheduleForm { info, id: Key::Number(1), draft } }
}

// Closest test: `the_form_shows_the_values_of_a_draft_only_when_the_page_has_shown_it`, about the values and not about the button (issue #1936).
#[test]
fn the_form_waits_for_a_changed_draft_and_for_the_names_of_its_links() {
    let waits = |app| attributes(app, "aria-disabled").contains(&"true".to_string());
    assert!(waits(form_of_a_link));
    assert!(waits(form::<7>));
    assert!(!waits(form::<8>));
}

// Closest test: the one above. A press can't be followed here to its message, whose timer needs a browser; the step `draft-links` presses.
#[test]
fn what_holds_a_publish_back_is_said() {
    let said = |changed, reading| {
        AppState::in_test_scope(|st| {
            let held = held_back(st, changed, reading);
            let said: Vec<String> = st.toasts.peek().iter().map(|t| t.text.clone()).collect();
            (held, said)
        })
    };
    let changed = vec![t!("items-draft-load-first")];
    assert_eq!(said(Some(Change::Shown), false), (true, changed.clone()));
    assert_eq!(said(Some(Change::Hidden), true), (true, changed));
    let reading = vec![t!("items-draft-links-reading")];
    assert_eq!(said(None, true), (true, reading));
    assert_eq!(said(None, false), (false, vec![]));
}

// Closest test: `a_time_and_a_way_make_the_request_and_anything_else_makes_none`; it cannot be extended because it reads what is sent, and
// this reads the choices the form offers, with the value set apart in Arabic (issue #1324).
#[test]
fn the_form_offers_the_draft_and_each_value_of_the_status() {
    let mut info = CollectionInfo::of_text("posts", &["status"]);
    info.fields[0].choices = vec!["draft".into(), "archived".into()];
    let offered = |info: &CollectionInfo| -> Vec<(String, String)> {
        ways(info).into_iter().map(|o| (o.value, o.label)).collect()
    };
    let keys: Vec<String> = offered(&info).into_iter().map(|(v, _)| v).collect();
    assert_eq!(keys, ["publish", "unpublish:draft", "unpublish:archived"]);
    crate::i18n::set_language("ar");
    let said = offered(&info);
    crate::i18n::set_language("en");
    assert!(said[2].1.contains("\u{2068}Archived\u{2069}"), "{said:?}");
    info.fields[0].choices.clear();
    assert_eq!(offered(&info).len(), 1, "no status to set");
}
