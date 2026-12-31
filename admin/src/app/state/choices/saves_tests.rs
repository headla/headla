//! The order of theme saves (issue #418): only the answer to the latest choice changes the page; a refusal of it brings back what the
//! account last confirmed.

use super::{Answer, Saves};

type R = Result<&'static str, &'static str>;

fn ok(p: &'static str) -> R {
    Ok(p)
}

fn refused(e: &'static str) -> R {
    Err(e)
}

#[test]
fn the_answer_to_the_latest_choice_is_shown() {
    let mut s = Saves::<&str, &str>::default();
    let a = s.start(|| "light");
    assert_eq!(s.answer(a, ok("light-saved")), Answer::Show("light-saved"));
}

#[test]
fn a_refused_latest_choice_brings_back_the_theme_before_it() {
    let mut s = Saves::<&str, &str>::default();
    let a = s.start(|| "system");
    assert_eq!(
        s.answer(a, refused("offline")),
        Answer::Revert("system", "offline")
    );
}

#[test]
fn an_answer_to_an_earlier_choice_never_changes_the_page() {
    let mut s = Saves::<&str, &str>::default();
    let a = s.start(|| "system");
    let b = s.start(|| "dark-shown");
    // Choice A answers after B is shown: B stays, whether A was saved or refused.
    assert_eq!(s.answer(a, ok("light")), Answer::Ignore);
    assert_eq!(s.answer(a, refused("offline")), Answer::Ignore);
    assert_eq!(s.answer(b, ok("dark")), Answer::Show("dark"));
}

#[test]
fn a_refused_later_choice_brings_back_what_the_account_last_confirmed() {
    let mut s = Saves::<&str, &str>::default();
    let a = s.start(|| "system");
    // While A is on its way the page already shows A; B must not take that as the theme to go back to.
    let b = s.start(|| "light-shown");
    assert_eq!(s.answer(a, refused("offline")), Answer::Ignore);
    assert_eq!(
        s.answer(b, refused("offline")),
        Answer::Revert("system", "offline")
    );
    // An earlier choice the account saved is what a later refusal goes back to.
    let c = s.start(|| "system");
    let d = s.start(|| "light-shown");
    assert_eq!(s.answer(c, ok("light")), Answer::Ignore);
    assert_eq!(
        s.answer(d, refused("offline")),
        Answer::Revert("light", "offline")
    );
}

#[test]
fn a_refused_latest_choice_waits_for_the_earlier_saves_before_it_goes_back() {
    // Review of #418: A then B are chosen, B is refused first, then A is saved. The account holds A, so the page shows A and says
    // why B did not stay; it never goes back to the theme before A.
    let mut s = Saves::<&str, &str>::default();
    let a = s.start(|| "system");
    let b = s.start(|| "light-shown");
    assert_eq!(s.answer(b, refused("offline")), Answer::Ignore);
    assert_eq!(s.answer(a, ok("light")), Answer::Revert("light", "offline"));
    // When the earlier save is refused too, the theme before both comes back, once.
    let c = s.start(|| "light");
    let d = s.start(|| "dark-shown");
    assert_eq!(s.answer(d, refused("offline")), Answer::Ignore);
    assert_eq!(
        s.answer(c, refused("offline")),
        Answer::Revert("light", "offline")
    );
}

#[test]
fn a_new_choice_replaces_a_refusal_that_is_still_waiting() {
    let mut s = Saves::<&str, &str>::default();
    let a = s.start(|| "system");
    let b = s.start(|| "light-shown");
    assert_eq!(s.answer(b, refused("offline")), Answer::Ignore);
    let c = s.start(|| "dark-shown");
    assert_eq!(s.answer(a, ok("light")), Answer::Ignore);
    assert_eq!(s.answer(c, ok("dark")), Answer::Show("dark"));
}
