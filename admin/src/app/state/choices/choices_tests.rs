//! Tests of the unanswered choices: an answer speaks only for the words its choice named. Closest test: `saves_tests.rs` (the order of
//! the answers of one word) cannot be extended because it knows no words; these cover choices of different words that overlap.

use super::{Change, Choices, Redraw, Started, Word};
use headla_wire::users::Preferences;
use serde_json::json;

/// Preferences with these three words; the custom theme is named after the theme, so a test sees that it goes with it.
fn prefs(theme: &str, size: &str, font: &str) -> Preferences {
    Preferences {
        theme: theme.into(),
        custom_theme: json!({ "name": theme }),
        text_size: size.into(),
        font: font.into(),
        ..Preferences::default()
    }
}

#[test]
fn an_answer_that_holds_an_older_word_keeps_the_newer_one_on_the_page() {
    // A theme click, then a size click whose request read the preferences before the theme committed.
    let (mut c, mut page) = (Choices::default(), prefs("light", "default", "default"));
    let theme = c.start(&[Word::Theme], &page);
    page = prefs("dark", "default", "default");
    let size = c.start(&[Word::TextSize], &page);
    page.text_size = "larger".into();
    let old_theme = Ok(prefs("light", "larger", "default"));
    assert_eq!(c.answer(&size, &old_theme, &mut page), None);
    assert_eq!(page, prefs("dark", "larger", "default"));
    // The theme's own answer holds the older size.
    let old_size = Ok(prefs("dark", "default", "default"));
    assert_eq!(c.answer(&theme, &old_size, &mut page), None);
    assert_eq!(page, prefs("dark", "larger", "default"));
}

#[test]
fn a_refused_word_goes_back_and_is_said_while_another_word_is_on_its_way() {
    let (mut c, mut page) = (Choices::default(), prefs("light", "default", "default"));
    let size = c.start(&[Word::TextSize], &page);
    page.text_size = "larger".into();
    let font = c.start(&[Word::Font], &page);
    page.font = "atkinson".into();
    let refused = Err("offline".to_string());
    assert_eq!(
        c.answer(&size, &refused, &mut page).as_deref(),
        Some("offline")
    );
    assert_eq!(page, prefs("light", "default", "atkinson"));
    let saved = Ok(prefs("light", "default", "atkinson"));
    assert_eq!(c.answer(&font, &saved, &mut page), None);
    assert_eq!(page, prefs("light", "default", "atkinson"));
}

#[test]
fn a_choice_of_two_words_shows_what_the_account_kept_of_both() {
    let (mut c, mut page) = (Choices::default(), prefs("light", "default", "default"));
    let both = c.start(&[Word::TextSize, Word::Font], &page);
    let saved = Ok(prefs("dark", "large", "atkinson"));
    assert_eq!(c.answer(&both, &saved, &mut page), None);
    assert_eq!(
        page,
        prefs("light", "large", "atkinson"),
        "the theme is not its word"
    );
}

/// A word the account holds as a text, with how a test sets and reads it on preferences.
type Setter = fn(&mut Preferences, &str);
type Getter = fn(&Preferences) -> Option<String>;

/// Every word that is saved as one text. The theme is set with its custom theme (named after it), as `save_theme` saves them.
fn personal_words() -> [(Word, Setter, Getter); 5] {
    [
        (
            Word::Theme,
            |p, v| {
                p.theme = v.into();
                p.custom_theme = json!({ "name": v });
            },
            |p| Some(format!("{}/{}", p.theme, p.custom_theme["name"])),
        ),
        (
            Word::TextSize,
            |p, v| p.text_size = v.into(),
            |p| Some(p.text_size.clone()),
        ),
        (
            Word::Font,
            |p, v| p.font = v.into(),
            |p| Some(p.font.clone()),
        ),
        (
            Word::Language,
            |p, v| p.language = Some(v.into()),
            |p| p.language.clone(),
        ),
        (
            Word::TimeZone,
            |p, v| p.time_zone = Some(v.into()),
            |p| p.time_zone.clone(),
        ),
    ]
}

/// What `get` reads after `set` put `v`.
fn read_as(set: Setter, get: Getter, v: &str) -> Option<String> {
    let mut p = Preferences::default();
    set(&mut p, v);
    get(&p)
}

/// The page shows `held`; the person chooses "a", then "b", before the account answers: the numbers of the two choices.
fn choose_a_then_b(
    c: &mut Choices,
    page: &mut Preferences,
    (word, set): (Word, Setter),
) -> (Started, Started) {
    let a = c.start(&[word], page);
    set(page, "a");
    let b = c.start(&[word], page);
    set(page, "b");
    (a, b)
}

/// The account holds "held"; the person chooses "a", then "b", before it answers.
fn held_then_a_then_b(word: Word, set: Setter) -> (Choices, Preferences, Started, Started) {
    let (mut c, mut page) = (Choices::default(), Preferences::default());
    set(&mut page, "held");
    let (a, b) = choose_a_then_b(&mut c, &mut page, (word, set));
    (c, page, a, b)
}

// Closest test: `a_refused_word_goes_back_and_is_said_while_another_word_is_on_its_way` (above) cannot be extended because it runs
// the size and the font only; these run every word through the same cases.
#[test]
fn the_last_choice_of_a_word_wins_whatever_the_order_of_the_answers() {
    for (word, set, get) in personal_words() {
        let (mut c, mut page, a, b) = held_then_a_then_b(word, set);
        let (mut saved_a, mut saved_b) = (Preferences::default(), Preferences::default());
        set(&mut saved_a, "a");
        set(&mut saved_b, "b");
        assert_eq!(c.answer(&b, &Ok(saved_b), &mut page), None);
        assert_eq!(c.answer(&a, &Ok(saved_a), &mut page), None);
        assert_eq!(get(&page), read_as(set, get, "b"), "{word:?}");
    }
}

#[test]
fn a_refused_last_choice_puts_back_what_the_account_holds_and_a_refused_older_one_changes_nothing()
{
    for (word, set, get) in personal_words() {
        let (mut c, mut page, a, b) = held_then_a_then_b(word, set);
        let refused = Err("no".to_string());
        assert_eq!(c.answer(&a, &refused, &mut page), None, "{word:?}");
        assert_eq!(get(&page), read_as(set, get, "b"));
        assert_eq!(c.answer(&b, &refused, &mut page).as_deref(), Some("no"));
        assert_eq!(get(&page), read_as(set, get, "held"), "{word:?}");
    }
}

#[test]
fn a_refusal_of_the_last_choice_is_said_when_the_older_save_answers_after_it() {
    // A is saved, B is refused first (it waits for A), then A answers: B's refusal comes with A's answer.
    for (word, set, get) in personal_words() {
        let (mut c, mut page, a, b) = held_then_a_then_b(word, set);
        let refused = Err("no".to_string());
        assert_eq!(c.answer(&b, &refused, &mut page), None, "{word:?}");
        let mut saved_a = Preferences::default();
        set(&mut saved_a, "a");
        let said = c.answer(&a, &Ok(saved_a), &mut page);
        assert_eq!(said.as_deref(), Some("no"), "{word:?}");
        assert_eq!(get(&page), read_as(set, get, "a"), "{word:?}");
    }
}

#[test]
fn an_answer_to_a_language_keeps_the_text_size_and_the_zone_on_the_page() {
    // This is what `the_answer_to_a_saved_language_keeps_the_text_size_on_the_page` of language.rs said of `keep_preferences`.
    let (mut c, mut page) = (Choices::default(), Preferences::default());
    page.text_size = "larger".into();
    let started = c.start(&[Word::Language], &page);
    let saved = Preferences {
        language: Some("ar".into()),
        time_zone: Some("Asia/Yangon".into()),
        ..Preferences::default()
    };
    assert_eq!(c.answer(&started, &Ok(saved), &mut page), None);
    assert_eq!(page.language.as_deref(), Some("ar"));
    assert_eq!(page.time_zone, None, "the zone is not its word");
    assert_eq!(page.text_size, "larger");
}

#[test]
fn a_change_names_its_words_and_edits_only_them() {
    let theme = Change::Theme(headla_wire::users::PreferencesChange {
        theme: "custom".into(),
        custom_theme: Some(json!({ "name": "mine" })),
    });
    let mut page = Preferences::default();
    theme.edit(&mut page);
    assert_eq!(
        (theme.words(), page.theme.as_str()),
        (vec![Word::Theme], "custom")
    );
    assert_eq!(page.custom_theme, json!({ "name": "mine" }));
    let mut page = prefs("light", "larger", "default");
    Change::Zone(Some("Asia/Yangon".into())).edit(&mut page);
    assert_eq!(page.time_zone.as_deref(), Some("Asia/Yangon"));
    page.time_zone = None;
    assert_eq!(page, prefs("light", "larger", "default"));
    Change::Language(Some("ar".into())).edit(&mut page);
    assert_eq!(page.language.as_deref(), Some("ar"));
    Change::Language(None).edit(&mut page);
    assert_eq!(page.language, None);
}

#[test]
fn a_choice_redraws_only_the_parts_of_its_words() {
    // Closest test: `a_change_names_its_words_and_edits_only_them` knows the words, not what the page draws for them.
    let none = Redraw::default();
    assert_eq!(Redraw::of(&[Word::TimeZone]), Redraw { zone: true, ..none });
    assert_eq!(
        Redraw::of(&[Word::Language]),
        Redraw {
            language: true,
            ..none
        }
    );
    assert_eq!(
        Redraw::of(&[Word::Theme]),
        Redraw {
            theme: true,
            ..none
        }
    );
    assert_eq!(
        Redraw::of(&[Word::Font]),
        Redraw {
            reading: true,
            ..none
        }
    );
}

#[test]
fn an_answer_of_an_earlier_session_changes_nothing_for_the_next_person() {
    for (word, set, get) in personal_words() {
        let (mut c, mut page, a, _) = held_then_a_then_b(word, set);
        c.forget();
        let mut next = Preferences::default();
        set(&mut next, "next");
        let started = c.start(&[word], &next);
        let mut saved = Preferences::default();
        set(&mut saved, "a");
        assert_eq!(c.answer(&a, &Err("no".into()), &mut page), None, "{word:?}");
        assert_eq!(c.answer(&a, &Ok(saved), &mut page), None, "{word:?}");
        let mut own = Preferences::default();
        set(&mut own, "mine");
        assert_eq!(c.answer(&started, &Ok(own), &mut page), None);
        assert_eq!(get(&page), read_as(set, get, "mine"), "{word:?}");
    }
}
