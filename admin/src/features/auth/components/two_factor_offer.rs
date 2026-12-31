//! The notice on the first administrator's start page (issue #1513): "Require two-factor sign-in for administrators". The button goes
//! through the person's own two-factor setup first (the account page; `finish` runs when they have saved their recovery codes) and then
//! switches the requirement on, so they never lock themselves out. "Not now" keeps the answer with the project; the notice comes once.

use crate::app::state::{start_page, AppState, Rights};
use crate::components::Alert;
use crate::features::auth::api::{session, two_factor_offer as offer};
use crate::features::users;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

const SETTINGS: &str = "headla:settings";

/// Is the notice for this person on this page? Only on their start page, and only for somebody who may change both the roles and the
/// setting that keeps the answer, so nobody sees a button that fails.
pub fn shown(may_change_roles: bool, may_answer: bool, on_start_page: bool) -> bool {
    may_change_roles && may_answer && on_start_page
}

/// May the person give the answer? The right to change the settings can be limited to some of them, so the setting itself is asked for.
fn may_answer(st: &AppState) -> bool {
    st.may_on(SETTINGS, "update") && Rights::changes(st, SETTINGS).field("two_factor_offer_closed")
}

/// What the check of a page found.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Found {
    Offer,
    Nothing,
    /// A request failed, so nobody knows whether there is something to offer (issue #1740).
    Failed,
}

/// What the check says on page `here`, when it was made for page `asked`; None while it does not count there. A new page asks again and
/// keeps the last answer until then; `Home` only leads to the start page.
fn found_on(asked: &Route, open: &Result<bool, String>, here: &Route) -> Option<Found> {
    if asked != here || *here == Route::Home {
        return None;
    }
    Some(match open {
        Ok(true) => Found::Offer,
        Ok(false) => Found::Nothing,
        Err(_) => Found::Failed,
    })
}

/// Switch the requirement on once the person has two-factor sign-in themselves (the end of the account page's setup). True when it is
/// on; false when nobody asked for it, or when a request failed (which is said) and the person can try again.
pub async fn finish(st: AppState) -> bool {
    let mut flag = st.two_factor_offer;
    if !flag() {
        return false;
    }
    flag.set(false);
    match offer::require(st).await {
        Ok(()) => {
            st.notify(t!("auth-offer-done"), false);
            true
        }
        Err(e) => {
            st.notify(e, true);
            false
        }
    }
}

/// A hidden marker of a check that ended without a notice: the self-test can then tell "no notice" from "no answer yet" and from "the
/// check failed".
fn marker(name: &'static str) -> Element {
    rsx! { span { hidden: true, "data-testid": name } }
}

#[component]
pub fn TwoFactorOffer() -> Element {
    let st = use_context::<AppState>();
    let mut gone = use_signal(|| false);
    // The reads of the state are inside, so the check runs again when the page, the schema or the abilities change.
    let open = use_resource(move || async move {
        let page = st.route();
        let first = st.schema.read().as_ref().and_then(|s| s.first_collection());
        let on_start = page == start_page(first, &|n| st.may(n));
        if !shown(
            st.may_on("headla:roles", "update"),
            may_answer(&st),
            on_start,
        ) {
            return (page, Ok(false));
        }
        (page, offer::open(st).await)
    });
    let found = match &*open.read() {
        Some((asked, answer)) => found_on(asked, answer, &st.route()),
        None => None,
    };
    let ready = matches!(*open.state().read(), UseResourceState::Ready);
    match found {
        Some(Found::Offer) if !gone() => {}
        Some(Found::Failed) if ready => return marker("two-factor-offer-failed"),
        Some(Found::Offer | Found::Nothing) if ready => return marker("two-factor-offer-settled"),
        _ => return rsx! {},
    }
    let yes = move |_| {
        let mut flag = st.two_factor_offer;
        flag.set(true);
        spawn(async move {
            // The live status, not `st.me`: a setup made earlier in this session has not refreshed it.
            match session::two_factor(st).await {
                Ok(s) if s.enabled => {
                    if finish(st).await {
                        gone.set(true);
                    }
                }
                Ok(_) => st.navigate(Route::Users(users::Route::Account)),
                // Nothing is known, so nothing is done: the notice stays for another try.
                Err(e) => {
                    flag.set(false);
                    st.notify(e, true);
                }
            }
        });
    };
    let later = move |_| {
        spawn(async move {
            match offer::answer(st).await {
                Ok(()) => gone.set(true),
                Err(e) => st.notify(e, true),
            }
        });
    };
    rsx! {
        div { class: "offer", "data-testid": "two-factor-offer",
            Alert { color: "accent", icon: "shield", title: t!("auth-offer-title"), role: "status".to_string(),
                p { class: "offer-text", {t!("auth-offer-text")} }
                div { class: "offer-actions",
                    button { class: "btn btn-filled btn-sm", r#type: "button", "data-testid": "offer-yes", onclick: yes, {t!("auth-offer-yes")} }
                    button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "offer-later", onclick: later, {t!("auth-offer-later")} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{found_on, may_answer, shown, Found};
    use crate::app::state::{AbilitiesRead, AppState};
    use crate::features::{items, users};
    use crate::router::Route;
    use dioxus::prelude::*;

    #[test]
    fn the_notice_is_for_somebody_who_may_change_roles_and_settings_on_their_start_page() {
        assert!(shown(true, true, true));
        assert!(!shown(false, true, true), "no right to change roles");
        assert!(!shown(true, false, true), "no right to keep the answer");
        assert!(!shown(true, true, false), "only on the start page");
    }

    // Closest test: the one above, which takes the rights as given; this one reads them from the abilities (issue #1740).
    #[test]
    fn a_right_to_change_only_other_settings_does_not_give_the_answer() {
        let granted = |rest: &str| {
            format!(r#"{{"granted":[{{"on":"headla:settings","privileges":{rest}}}]}}"#)
        };
        AppState::in_test_scope(|mut st| {
            assert!(!may_answer(&st), "nothing is known yet");
            for (rest, may) in [
                (r#"["select"]"#, false),
                (r#"["update"],"update_fields":["project_name"]"#, false),
                (
                    r#"["update"],"update_fields":["two_factor_offer_closed"]"#,
                    true,
                ),
                (r#"["update"]"#, true),
            ] {
                let read = serde_json::from_str(&granted(rest)).unwrap();
                st.abilities.set(Some(AbilitiesRead::Known(read)));
                assert_eq!(may_answer(&st), may, "{rest}");
            }
        });
    }

    // Closest test: the first of this file, about who sees the notice; this one is about when the answer counts (issue #1740).
    #[test]
    fn an_answer_counts_only_for_the_page_it_was_asked_for_and_never_before_the_start_page() {
        let list = Route::Items(items::Route::List("articles".into()));
        let account = Route::Users(users::Route::Account);
        let offered = Ok(true);
        assert_eq!(found_on(&list, &offered, &list), Some(Found::Offer));
        assert_eq!(found_on(&list, &Ok(false), &list), Some(Found::Nothing));
        assert_eq!(
            found_on(&list, &Err("busy".into()), &list),
            Some(Found::Failed),
            "a failed check is not \"nothing to offer\""
        );
        assert_eq!(
            found_on(&account, &offered, &list),
            None,
            "the answer of the page before"
        );
        assert_eq!(
            found_on(&Route::Home, &offered, &Route::Home),
            None,
            "the start page is not open yet"
        );
    }
}
