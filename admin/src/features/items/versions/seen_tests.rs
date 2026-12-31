//! The tests of `seen`.

use super::*;
use serde_json::json;

/// The draft in this version, as the person is shown it.
fn draft(version: i64, data: Value) -> Draft {
    Draft {
        version,
        data,
        ..Draft::default()
    }
}

/// The same draft with a field that the person is not shown.
fn hiding(draft: Draft) -> Draft {
    Draft {
        hidden: true,
        ..draft
    }
}

/// The answer of a save that was added to the version `previous`; presets filled in the fields `presets`.
fn answer(draft: Draft, previous: Option<i64>, presets: &[&str]) -> SavedDraft {
    SavedDraft {
        draft,
        presets: presets.iter().map(|p| p.to_string()).collect(),
        previous_version: previous,
    }
}

// Issue #1853. Closest test: `the_fields_of_a_draft_are_put_into_the_form_and_the_rest_stays` in `draft`, about what the form shows of a draft;
// this is about what the person knew of it before.
#[test]
fn what_somebody_else_put_into_a_draft_is_unseen_until_it_is_loaded() {
    let seen = Seen::of(Some(draft(5, json!({"title": "Soon"}))));
    let change = |version, data| seen.change(&draft(version, data));
    assert_eq!(change(5, json!({"title": "Soon"})), None);
    let shown = Some(Change::Shown);
    assert_eq!(change(6, json!({"title": "Other"})), shown);
    assert_eq!(change(6, json!({"title": "Soon", "slug": "s"})), shown);
    // Issue #1936: another version is another draft, also when a field went, or nothing the person can see is another.
    assert_eq!(change(6, json!({})), shown, "a field that went");
    assert_eq!(change(6, json!({"title": "Soon"})), shown, "saved again");
    let none = Seen::of(None);
    let first = draft(6, json!({"title": "Soon"}));
    assert_eq!(none.change(&first), shown, "no draft was there");
    assert_eq!(Seen::of(Some(first.clone())).change(&first), None, "loaded");
}

// Closest test: the one above, where the person is shown all of the draft (issue #1936).
#[test]
fn a_change_of_a_field_that_is_not_shown_has_its_own_words() {
    let title = |version| draft(version, json!({"title": "Soon"}));
    let hidden = Some(Change::Hidden);
    let seen = Seen::of(Some(hiding(title(5))));
    assert_eq!(seen.change(&hiding(title(5))), None);
    assert_eq!(seen.change(&hiding(title(6))), hidden);
    assert_eq!(seen.change(&title(6)), hidden, "the hidden field went");
    assert_eq!(Seen::of(Some(title(5))).change(&hiding(title(6))), hidden);
    let both = hiding(draft(6, json!({"title": "Other"})));
    assert_eq!(seen.change(&both), Some(Change::Shown));
    let words = [Change::Hidden, Change::Shown].map(Change::text);
    assert!(words[0].contains("not shown to you"), "{words:?}");
    assert!(words[1].starts_with("This draft was changed."), "{words:?}");
}

// Closest test: `what_somebody_else_put_into_a_draft_is_unseen_until_it_is_loaded`, where the person saves nothing.
#[test]
fn the_persons_own_save_is_seen_and_what_somebody_saved_before_it_is_not() {
    let seen = Seen::of(Some(draft(5, json!({"title": "Soon"}))));
    let mine = json!({"title": " Mine "});
    let own = draft(6, json!({"title": "Mine"}));
    let after = seen.after_save(&mine, &answer(own.clone(), Some(5), &[]));
    assert_eq!(after.change(&own), None);
    // Somebody changed the slug, then the person saves the title.
    let both = draft(7, json!({"title": "Mine", "slug": "theirs"}));
    let after = seen.after_save(&mine, &answer(both.clone(), Some(6), &[]));
    assert_eq!(after.change(&both), Some(Change::Shown));
    // It stays unseen after the next save of the person, until the draft is loaded or made anew.
    let next = draft(8, json!({"title": "Mine", "slug": "theirs"}));
    let again = after.after_save(&mine, &answer(next.clone(), Some(7), &[]));
    assert_eq!(again.change(&next), Some(Change::Shown));
    let anew = after.after_save(&mine, &answer(own.clone(), None, &[]));
    assert_eq!(anew.changed, None, "the draft holds only this save");
    // Somebody else saved only the field that the person sends now: nothing of theirs is left.
    let alone = Seen::default().after_save(&mine, &answer(own.clone(), Some(5), &[]));
    assert_eq!(alone.change(&own), None);
    // A hidden field: seen as far as it can be when the save follows the draft the person knew, and not when one lies between.
    let more = hiding(own);
    let known = Seen::of(Some(hiding(draft(5, json!({"title": "Soon"})))));
    let after = |previous| known.after_save(&mine, &answer(more.clone(), Some(previous), &[]));
    assert_eq!(after(5).change(&more), None);
    let more_since = after(4);
    assert_eq!(more_since.change(&more), Some(Change::Hidden));
}

// Closest test: the one above, where the draft holds only what somebody sent.
#[test]
fn a_field_that_a_preset_of_this_save_filled_in_is_seen_and_one_that_somebody_sent_is_not() {
    let sent = json!({"title": "Mine"});
    let filled = draft(2, json!({"title": "Mine", "status": "archived"}));
    let saved = answer(filled.clone(), Some(1), &["status"]);
    let seen = Seen::default().after_save(&sent, &saved);
    assert_eq!(seen.change(&filled), None);
    // Somebody else sends another status: neither the draft as it is read then, nor the next save, makes it seen.
    let theirs = draft(3, json!({"title": "Mine", "status": "published"}));
    assert_eq!(seen.change(&theirs), Some(Change::Shown));
    let theirs = draft(4, theirs.data);
    let next = seen.after_save(&sent, &answer(theirs.clone(), Some(3), &[]));
    assert_eq!(next.change(&theirs), Some(Change::Shown));
}

// Closest test: `the_persons_own_save_is_seen_and_what_somebody_saved_before_it_is_not`, about the draft of the save; this is about an older one that
// a slower read brings after it (issue #1936).
#[test]
fn a_draft_from_before_the_persons_own_save_is_neither_shown_nor_a_change() {
    let old = draft(5, json!({"title": "Soon"}));
    let own = draft(6, json!({"title": "Mine"}));
    let saved = answer(own.clone(), Some(5), &[]);
    let seen = Seen::of(Some(old.clone())).after_save(&json!({"title": "Mine"}), &saved);
    assert_eq!(seen.change(&old), None);
    assert_eq!(seen.newest(old), own);
    assert_eq!(seen.newest(own.clone()), own);
    // The same version read again is shown as the server answers it now: the person may have lost the right to read a field.
    let less = hiding(draft(6, json!({})));
    assert_eq!(seen.newest(less.clone()), less);
    let later = draft(7, json!({"title": "Theirs"}));
    assert_eq!(seen.newest(later.clone()), later);
}
