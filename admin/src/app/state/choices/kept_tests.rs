//! Tests of the choices kept for the next page (issue #1804). The closest tests are in `choices_tests.rs`: they settle answers on one
//! page and know no reload, and that file is close to the 300-line limit.

use super::super::{Change, Word};
use super::{Kept, KEPT_FOR_MS};
use crate::api::fake;
use crate::app::state::AppState;
use crate::platform::storage;
use crate::platform::time::now_ms;
use headla_wire::users::{Me, PreferencesChange, ReadingChange, User};
use serde_json::{json, Value};

fn theme(word: &str, custom_theme: Option<Value>) -> Change {
    Change::Theme(PreferencesChange {
        theme: word.into(),
        custom_theme,
    })
}

fn reading(text_size: Option<&str>, font: Option<&str>) -> Change {
    Change::Reading(ReadingChange {
        text_size: text_size.map(String::from),
        font: font.map(String::from),
    })
}

/// These choices, made at the time 0, as the next page reads them from the browser.
fn stored(changes: &[Change]) -> Kept {
    let mut kept = Kept::default();
    changes.iter().for_each(|change| kept.choose(change, 0.0));
    stored_again(&kept)
}

/// What the browser gives back for `kept`.
fn stored_again(kept: &Kept) -> Kept {
    serde_json::from_value(json!(kept)).unwrap()
}

#[test]
fn the_last_choice_of_each_word_is_kept_with_the_colours_and_the_font_chosen_before_it() {
    let kept = stored(&[
        theme("custom", Some(json!({"base": "dark"}))),
        theme("light", None),
        reading(Some("large"), Some("atkinson")),
        reading(Some("small"), None),
        reading(None, Some("default")),
        Change::Language(Some("de".into())),
        Change::Language(None),
        Change::Zone(Some("Asia/Yangon".into())),
    ]);
    let last = [
        theme("light", Some(json!({"base": "dark"}))),
        reading(Some("small"), Some("default")),
        Change::Language(None),
        Change::Zone(Some("Asia/Yangon".into())),
    ];
    assert_eq!(kept.changes(0.0), last);
    // Colours that were removed stay removed, and a word nobody chose is not kept.
    let removed = theme("light", Some(Value::Null));
    assert_eq!(
        stored(std::slice::from_ref(&removed)).changes(0.0),
        [removed]
    );
    let zone = Change::Zone(None);
    assert_eq!(stored(std::slice::from_ref(&zone)).changes(0.0), [zone]);
}

#[test]
fn an_answered_word_is_kept_no_longer_and_the_others_stay() {
    let (language, zone) = (Change::Language(Some("de".into())), Change::Zone(None));
    let all = || {
        stored(&[
            theme("dark", Some(json!({"base": "dark"}))),
            reading(Some("large"), Some("atkinson")),
            language.clone(),
            zone.clone(),
        ])
    };
    let mut kept = all();
    kept.answered(Word::Theme);
    kept.answered(Word::TextSize);
    let left = [
        reading(None, Some("atkinson")),
        language.clone(),
        zone.clone(),
    ];
    assert_eq!(kept.changes(0.0), left);
    let mut kept = all();
    let words = [
        Word::Theme,
        Word::TextSize,
        Word::Font,
        Word::Language,
        Word::TimeZone,
    ];
    for word in words {
        assert!(!kept.is_empty(), "{word:?} is not answered");
        kept.answered(word);
    }
    assert!(kept.is_empty());
}

#[test]
fn an_old_choice_is_never_put_over_a_newer_one_of_another_browser() {
    let at = |now: f64| {
        let mut kept = Kept::default();
        kept.choose(&theme("dark", None), 1_000.0);
        kept.changes(now).len()
    };
    assert_eq!(at(1_000.0 + KEPT_FOR_MS), 1);
    assert_eq!(at(1_001.0 + KEPT_FOR_MS), 0, "too old");
    assert_eq!(at(999.0), 0, "the clock went back");
    // A later choice does not make the old one young again.
    let mut kept = stored(&[theme("dark", None)]);
    let (later, language) = (KEPT_FOR_MS + 1.0, Change::Language(None));
    kept.choose(&language, later);
    assert_eq!(stored_again(&kept).changes(later), [language]);
    kept.answered(Word::Language);
    assert!(kept.is_empty(), "the time alone is nothing to keep");
}

#[test]
fn each_choice_has_its_own_minute() {
    let last = KEPT_FOR_MS - 1.0;
    let left_at = |now: f64, choices: &[(Change, f64)]| {
        let mut kept = Kept::default();
        choices.iter().for_each(|(c, at)| kept.choose(c, *at));
        stored_again(&kept).changes(now)
    };
    // A second choice inside the minute of the first does not make the first one young again.
    let zone = Change::Zone(None);
    let two = [(theme("dark", None), 0.0), (zone.clone(), last)];
    assert_eq!(left_at(KEPT_FOR_MS, &two).len(), 2);
    assert_eq!(left_at(KEPT_FOR_MS + 1.0, &two), [zone]);
    // The size and the font are chosen apart, and so are the theme and the colours of a custom one.
    let four = [
        (reading(Some("large"), None), 0.0),
        (theme("custom", Some(json!({"base": "dark"}))), 0.0),
        (reading(None, Some("atkinson")), last),
        (theme("light", None), last),
    ];
    let left = [theme("light", None), reading(None, Some("atkinson"))];
    assert_eq!(left_at(KEPT_FOR_MS + 1.0, &four), left);
}

/// The person `id` arrives on a page; their account holds the system theme.
fn arrives(st: AppState, id: &str) {
    st.show_person(Me {
        user: User {
            id: id.into(),
            ..User::default()
        },
        ..Me::default()
    });
}

/// The person `id` chooses the dark theme; the save is on its way when the page goes (its task is never finished here).
fn chooses_dark_and_leaves(id: &str) {
    fake::run(|st| async move {
        arrives(st, id);
        st.choose(theme("dark", None));
    })
    .unwrap();
}

/// The page is reloaded and the person `id` arrives: the theme they see.
fn theme_after_a_reload(id: &str) -> String {
    super::super::page::new_page();
    fake::run(|st| async move {
        arrives(st, id);
        st.preferences().choice.id().to_string()
    })
    .unwrap()
}

/// Choose `word` and wait for the answer of the account, which saved it.
async fn saved(st: AppState, word: &str) {
    let answer = json!({"theme": word, "text_size": "default", "font": "default"});
    fake::answer(200, json!({ "data": answer }));
    let begun = st.begin(theme(word, None)).unwrap();
    st.settle(begun).await.0.unwrap();
}

#[test]
fn a_page_reloaded_before_the_account_answered_shows_the_choice() {
    chooses_dark_and_leaves("u1");
    assert_eq!(theme_after_a_reload("u1"), "dark");
    let other = theme_after_a_reload("u2");
    assert_eq!(other, "system", "another person on the same browser");
}

#[test]
fn a_reload_does_not_make_a_kept_choice_young_again() {
    let mut kept = Kept::default();
    kept.choose(&theme("dark", None), now_ms() - KEPT_FOR_MS / 2.0);
    storage::set_json("headla.choices.u1", &kept);
    assert_eq!(theme_after_a_reload("u1"), "dark");
    let after: Option<Kept> = storage::get_json("headla.choices.u1");
    assert_eq!(after, Some(kept));
}

#[test]
fn a_choice_saved_again_after_the_reload_and_refused_goes_back_to_what_the_account_holds() {
    chooses_dark_and_leaves("u1");
    assert_eq!(theme_after_a_reload("u1"), "dark");
    let refused = super::super::page::refuse_first(Word::Theme, "busy");
    assert_eq!(refused, (Some("busy".into()), "system".into()));
}

#[test]
fn a_choice_the_account_answered_or_a_sign_out_leaves_nothing_for_the_next_page() {
    fake::run(|st| async move {
        arrives(st, "u1");
        st.choose(Change::Zone(None));
        saved(st, "dark").await;
        assert!(
            storage::get("headla.choices.u1").is_some(),
            "the zone is not answered"
        );
    })
    .unwrap();
    assert_eq!(theme_after_a_reload("u1"), "system");
    super::super::page::new_page();
    fake::run(|st| async move {
        arrives(st, "u3");
        saved(st, "light").await;
        assert_eq!(storage::get("headla.choices.u3"), None, "all is answered");
        let begun = st.begin(theme("dark", None)).unwrap();
        fake::answer(204, Value::Null);
        st.sign_out().await;
        // An answer that comes after the sign-out says and keeps nothing either.
        let (result, refusal) = st.settle(begun).await;
        assert!(result.is_err() && refusal.is_none(), "{refusal:?}");
        assert_eq!(storage::get("headla.choices.u3"), None);
        assert_eq!(storage::get("headla.choices.anonymous"), None);
    })
    .unwrap();
    assert_eq!(theme_after_a_reload("u3"), "system");
}

#[test]
fn a_choice_stays_kept_while_an_earlier_one_of_its_word_is_unanswered() {
    fake::run(|st| async move {
        arrives(st, "u1");
        st.choose(theme("light", None));
        saved(st, "dark").await;
    })
    .unwrap();
    // The account may still store the earlier choice last.
    assert_eq!(theme_after_a_reload("u1"), "dark");
}
