//! Tests of `language_left.rs`: the result of a step that changed the language, and no page loaded before the account holds a
//! language picked from the menu (issue #446).

use super::ended;
use crate::steps::settings::kept::tests::step_sources;

/// The lines of `text` where a page is loaded (`.goto(`) after a language was picked from the menu (`pick(`) in the same function,
/// with no wait for the account to hold it (`saved_is(`) in between. The menu saves the language in the background, so a page
/// loaded at once can cancel the save and come up in the language before (review of issue #446: the activity list in English, not
/// Arabic, so "the times do not name the month in Arabic").
fn loads_before_saved(text: &str) -> Vec<usize> {
    let (mut picked, mut out) = (false, vec![]);
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("async fn ") || line.contains(" async fn ") {
            picked = false;
        }
        if line.contains("saved_is(") {
            picked = false;
        }
        if line.contains(".goto(") && picked {
            out.push(i + 1);
        }
        if line.contains("pick(a, ") {
            picked = true;
        }
    }
    out
}

/// Review of issue #446. A new test: the closest is `every_step_that_saves_project_settings_puts_them_back_through_kept` of
/// `steps/settings/kept_tests.rs`, which reads the same step files for a different rule (settings put back), so it cannot hold
/// this one.
#[test]
fn a_page_is_loaded_after_a_picked_language_only_once_the_account_holds_it() {
    let text = "async fn x() {\n    pick(a, \"ar\").await?;\n    a.goto(\"/admin/activity\").await?;\n}\n\
                async fn y() {\n    pick(a, \"ar\").await?;\n    saved_is(t, token, &ar).await?;\n    a.goto(\"/\").await?;\n}\n\
                async fn z() {\n    a.goto(\"/\").await?;\n}";
    assert_eq!(loads_before_saved(text), [3]);
    let early: Vec<String> = step_sources()
        .iter()
        .flat_map(|(name, text)| loads_before_saved(text).into_iter().map(move |l| format!("{name}:{l}")))
        .collect();
    assert!(early.is_empty(), "a page loaded before the account holds the picked language: {early:?}");
}

/// Issue #446: a languages step that stopped left the page in Arabic without saying so; coming back to English is part of its
/// result. A new test: the closest is `the_step_fault_is_kept_and_a_failed_put_back_is_never_silent` of
/// `steps/settings/kept_tests.rs`, which joins a fault of putting settings back, not of the page's language.
#[test]
fn the_step_fault_is_kept_and_a_page_not_back_in_english_is_never_silent() {
    assert_eq!(ended(Ok("done".into()), Ok(())), Ok("done; the admin is back in English".into()));
    assert_eq!(ended(Err("no month".into()), Ok(())), Err("no month".into()));
    assert_eq!(
        ended(Ok("done".into()), Err("in \"ar\"".into())),
        Err("the admin is not back in English: in \"ar\"".into())
    );
    assert_eq!(
        ended(Err("no month".into()), Err("in \"ar\"".into())),
        Err("no month; the admin is not back in English either: in \"ar\"".into())
    );
}
