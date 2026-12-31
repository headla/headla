//! Tests of what the side panel's save does to a panel that was closed, changed or opened again while it ran (issue #1350). The tests of
//! its requests are in `save_tests.rs`, which would pass its size limit with these.

use super::super::drive_tests::{asked, changed, drive, held, refused, Done};
use super::super::level::Scope;
use super::super::preset::{Fill, Preset};
use super::tests::{draft, left_open, made, plan, read, ONLY_RULE, REST};
use super::*;
use crate::api::fake;
use serde_json::Value;

/// Save a new rule for `articles`, `select`, as an untouched panel of that cell sends it.
async fn save_new_rule(st: AppState, panel: Signal<Option<CellDraft>>) {
    let plan = plan(PolicyChange::Create(PolicyBody::default()));
    save_plan_now(st, plan, draft("articles", "select"), panel).await;
}

/// Save a new rule for `articles`, `select`; while the rule is on its way the panel turns to `then`. The grant is answered by `answer`.
fn left(then: Option<CellDraft>, answer: (u16, Value)) -> Done<Option<CellDraft>> {
    drive(vec![held(&[])], |st| {
        let mut panel = Signal::new(Some(draft("articles", "select")));
        let (status, body) = made();
        fake::answer_after(status, body, move || panel.set(then));
        fake::answer(answer.0, answer.1);
        async move {
            save_new_rule(st, panel).await;
            panel()
        }
    })
}

// The closest test is `the_side_panel_save_reads_the_abilities_again` (save_tests.rs); it cannot be extended, because its panel stays on
// one cell, and here the person closes it or opens another cell while the rule is on its way.
#[test]
fn a_save_reaches_only_the_panel_of_its_own_cell() {
    let sent = asked(&[
        ("GET", "/policies"),
        ("POST", "/policies"),
        ("POST", "/permissions"),
    ]);
    let message = format!("See articles: {ONLY_RULE}. {REST}");
    let elsewhere = [
        None,
        Some(draft("articles", "update")),
        Some(draft("pages", "select")),
    ];
    for then in elsewhere {
        let d = left(then.clone(), refused());
        assert_eq!(d.asked, sent, "the save goes on to its end");
        assert_eq!(d.after, then, "the open draft is untouched");
        assert_eq!(d.errors, [message.as_str()]);
        assert_eq!((d.reads, d.reloads), (1, 1), "the rule was saved");
        let d = left(then.clone(), made());
        assert_eq!(d.after, then, "the other panel stays open");
        changed(&d);
    }
    // The same cell, opened again: it gets the policy that was made, and the refusal.
    let d = left(Some(draft("articles", "select")), refused());
    assert_eq!(d.after.map(read), left_open(Some(9), ONLY_RULE, REST));
    assert!(d.errors.is_empty(), "{:?}", d.errors);
    // Opened again only while the grant is on its way: the same, so the next Done changes that policy.
    let d = drive(vec![held(&[]), made()], |st| {
        let mut panel = Signal::new(None);
        let (status, body) = refused();
        let again = move || panel.set(Some(draft("articles", "select")));
        fake::answer_after(status, body, again);
        async move {
            save_new_rule(st, panel).await;
            panel().map(read)
        }
    });
    assert_eq!(d.after, left_open(Some(9), ONLY_RULE, REST));
}

// The closest test is `a_save_reaches_only_the_panel_of_its_own_cell` above; it cannot be extended, because it would pass the length
// limit of a function, and its panel of the same cell was not edited.
#[test]
fn a_save_that_went_through_closes_only_the_choices_it_sent() {
    let sent = || draft("articles", "select");
    // Opened again with the same choices, also with what an earlier try left in it: nothing in it is lost.
    let tried = CellDraft {
        policy: Some(9),
        error: "an earlier refusal".to_string().into(),
        ..sent()
    };
    for same in [sent(), tried] {
        let d = left(Some(same), made());
        assert_eq!(d.after, None, "the panel closes");
        changed(&d);
    }
    // Edited while the save ran: each kind of choice keeps the panel, with its edits.
    let own = || Scope::Own("author".into());
    let edits = [
        CellDraft {
            items: own(),
            ..sent()
        },
        CellDraft {
            fields: Some(vec!["title".into()]),
            ..sent()
        },
        CellDraft {
            save: own(),
            ..sent()
        },
        CellDraft {
            presets: vec![Preset::new("author", Fill::Person)],
            ..sent()
        },
    ];
    for edited in edits {
        let d = left(Some(edited.clone()), made());
        assert_eq!(d.after, Some(edited.clone()), "the edits are still there");
        changed(&d);
        // What an earlier try said is over: the panel would say "only the rule was saved" beside "Access saved".
        let refused_before = CellDraft {
            error: "an earlier refusal".to_string().into(),
            ..edited.clone()
        };
        let d = left(Some(refused_before), made());
        assert_eq!(d.after, Some(edited), "the edits stay, the refusal goes");
    }
}

// The closest test is `a_save_reaches_only_the_panel_of_its_own_cell` above; it cannot be extended, because its panel is still there: a
// page that was left takes the panel's signal with it, and writing to that would stop the admin.
#[test]
fn a_save_outlives_the_page_it_was_sent_from() {
    let d = drive(vec![held(&[]), made(), refused()], |st| {
        let panel = Signal::new(Some(draft("articles", "select")));
        panel.manually_drop();
        async move {
            save_new_rule(st, panel).await;
        }
    });
    assert_eq!(d.errors, [format!("See articles: {ONLY_RULE}. {REST}")]);
}
