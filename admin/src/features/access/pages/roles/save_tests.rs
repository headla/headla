//! Tests of the side panel's save (issues #608, #801, #1288, #1350), driven against the fake server: the order of its requests, what a
//! refusal leaves and says, and an access removed meanwhile. What becomes of a panel that was closed or changed while the save ran is
//! tested in `save_left_tests.rs`.

use super::super::actions::choose_no_now;
use super::super::drive_tests::{asked, changed, drive, held, ok, refused, Done};
use super::super::level::draft_of;
use super::*;
use crate::api::fake;
use futures_util::future::join;
use futures_util::FutureExt;
use headla_wire::access::{Policy, PolicyBody};
use serde_json::{json, Value};

const REASON: &str = "Your role can't do this.";
pub(super) const ONLY_RULE: &str = "Only the rule was saved";
pub(super) const REST: &str = "The rest of the access is unchanged. Your role can't do this.";

/// The panel as a save left it: the row policy its draft changes, and the title and the text of its error; None: it is closed.
pub(super) type Left = Option<(Option<i64>, String, String)>;

pub(super) fn left_open(policy: Option<i64>, title: &str, text: &str) -> Left {
    Some((policy, title.into(), text.into()))
}

pub(super) fn read(d: CellDraft) -> (Option<i64>, String, String) {
    (d.policy, d.error.title, d.error.text)
}

/// What saving the cell `articles`, `select` of `r-1` does.
pub(super) fn plan(policy: PolicyChange) -> Plan {
    Plan {
        grant: GrantBody {
            role: "r-1".into(),
            collection: "articles".into(),
            privilege: "select".into(),
            effect: "allow".into(),
            columns: None,
            presets: None,
        },
        policy,
    }
}

pub(super) fn draft(collection: &str, privilege: &str) -> CellDraft {
    draft_of(&[], &[], "r-1", collection, privilege)
}

pub(super) fn made() -> (u16, Value) {
    let policy = Policy {
        id: 9,
        ..Policy::default()
    };
    (201, json!({ "data": policy }))
}

/// A rule the cell does not have yet, and a change of rule 3.
fn new_and_changed() -> [PolicyChange; 2] {
    let body = PolicyBody::default;
    [
        PolicyChange::Create(body()),
        PolicyChange::Update(3, body()),
    ]
}

/// Save the side panel with `policy`.
fn saved(policy: PolicyChange, answers: Vec<(u16, Value)>) -> Done<Left> {
    drive(answers, |st| {
        let panel = Signal::new(Some(draft("articles", "select")));
        async move {
            save_plan_now(st, plan(policy), draft("articles", "select"), panel).await;
            panel().map(read)
        }
    })
}

// The closest test is `the_levels_of_a_cell_read_the_abilities_again` (actions_tests.rs); it cannot be extended, because the side panel
// shows a refusal in itself, not as a message, and stays open.
#[test]
fn the_side_panel_save_reads_the_abilities_again() {
    let (policies, grant) = (("GET", "/policies"), ("POST", "/permissions"));
    let [create, update] = new_and_changed();
    // A rule is saved before the access it limits, and taken away after it (issue #1288). What the server holds now comes first.
    for (policy, now, expected) in [
        (PolicyChange::Keep, held(&[]), vec![grant]),
        (create, held(&[]), vec![("POST", "/policies"), grant]),
        (update, held(&[3]), vec![("PATCH", "/policies/3"), grant]),
        (
            PolicyChange::Remove(3),
            held(&[3]),
            vec![grant, ("DELETE", "/policies/3")],
        ),
    ] {
        let mut answers = vec![now];
        answers.extend(expected.iter().map(|_| made()));
        let d = saved(policy, answers);
        assert_eq!(d.asked, asked(&[vec![policies], expected].concat()));
        changed(&d);
        assert_eq!(d.after, None, "the panel closes");
    }
}

// The closest test is `the_side_panel_save_reads_the_abilities_again` above, which held these cases until it was too long: there every
// request goes through, here the first change is refused.
#[test]
fn a_save_refused_at_its_first_change_leaves_all_as_it_was() {
    // Rules that cannot be read, or a refused rule, never leave access without it. Nothing was saved, so the panel says only why.
    for rule in new_and_changed() {
        let d = saved(rule.clone(), vec![refused()]);
        assert_eq!((d.asked.len(), d.reloads), (1, 0), "nothing was sent");
        assert_eq!(d.after, left_open(None, "", REASON));
        let d = saved(rule, vec![held(&[]), refused()]);
        assert_eq!((d.asked.len(), d.reloads), (2, 0), "no grant was sent");
        assert_eq!(d.after, left_open(None, "", REASON));
    }
    for policy in [PolicyChange::Keep, PolicyChange::Remove(3)] {
        let d = saved(policy, vec![held(&[]), refused()]);
        assert_eq!((d.reads, d.reloads), (0, 0));
        assert_eq!(d.after, left_open(None, "", REASON));
    }
}

// The closest test is `a_save_refused_at_its_first_change_leaves_all_as_it_was` above: there nothing was saved, here one part was.
#[test]
fn a_save_refused_half_way_says_which_part_was_saved() {
    // A rule saved before a refused grant is said to be saved, and the next try changes it instead of making a second one (issue #1350).
    for rule in new_and_changed() {
        let d = saved(rule, vec![held(&[]), made(), refused()]);
        assert_eq!((d.reads, d.reloads), (1, 1), "the rule was saved");
        assert!(d.errors.is_empty(), "said in the panel, not as a message");
        assert_eq!(d.after, left_open(Some(9), ONLY_RULE, REST));
    }
    let d = saved(PolicyChange::Remove(3), vec![held(&[3]), ok(), refused()]);
    assert_eq!((d.reads, d.reloads), (1, 1), "the grant was saved");
    assert!(d.errors.is_empty(), "said in the panel, not as a message");
    let kept =
        "The access was saved, but its old rule could not be removed. Your role can't do this.";
    assert_eq!(d.after, left_open(None, "The old rule still applies", kept));
}

// The closest test is `the_side_panel_save_reads_the_abilities_again` above; it cannot be extended, because its panel knows the row
// policies the server holds, and here a panel opened too early does not.
#[test]
fn a_save_goes_by_the_rules_the_server_holds_now() {
    let body = PolicyBody::default;
    let grant = ("POST", "/permissions");
    for (policy, now, expected) in [
        // The rule was made meanwhile: it is changed, or taken away when no rule is asked for.
        (
            PolicyChange::Create(body()),
            &[9, 10][..],
            vec![("PATCH", "/policies/9"), grant],
        ),
        (
            PolicyChange::Keep,
            &[9],
            vec![grant, ("DELETE", "/policies/9")],
        ),
        // The rule is one of several, or was taken away meanwhile.
        (
            PolicyChange::Update(3, body()),
            &[5, 3],
            vec![("PATCH", "/policies/3"), grant],
        ),
        (
            PolicyChange::Update(3, body()),
            &[],
            vec![("POST", "/policies"), grant],
        ),
        (
            PolicyChange::Remove(3),
            &[5, 3],
            vec![grant, ("DELETE", "/policies/3")],
        ),
        (PolicyChange::Remove(3), &[], vec![grant]),
        // The rule was replaced by another one meanwhile: no rule was asked for, so that one goes.
        (
            PolicyChange::Remove(3),
            &[5],
            vec![grant, ("DELETE", "/policies/5")],
        ),
    ] {
        let mut answers = vec![held(now)];
        answers.extend(expected.iter().map(|_| made()));
        let d = saved(policy, answers);
        assert_eq!(
            d.asked,
            asked(&[vec![("GET", "/policies")], expected].concat())
        );
        changed(&d);
    }
}

// The closest test is `a_save_reaches_only_the_panel_of_its_own_cell` (save_left_tests.rs); it cannot be extended, because its panel only closes, and
// here a second change of the same cell is asked for before the first one has ended.
#[test]
fn a_removal_asked_for_during_a_save_has_the_last_word() {
    let grants = json!({"data": [{"id": 5, "role": "r-1", "collection": "articles", "privilege": "select", "effect": "allow", "columns": null}]});
    let d = drive(vec![held(&[])], |st| {
        let mut panel = Signal::new(Some(draft("articles", "select")));
        let (status, body) = made();
        fake::answer_held(status, body);
        for (status, body) in [ok(), (200, grants), ok(), held(&[9]), ok()] {
            fake::answer(status, body);
        }
        let plan = plan(PolicyChange::Create(PolicyBody::default()));
        let cell = CellKey::of(&plan.grant);
        async move {
            let mut both = Box::pin(join(
                save_plan_now(st, plan, draft("articles", "select"), panel),
                choose_no_now(st, cell),
            ));
            let soon = (&mut both).now_or_never();
            panel.set(None);
            fake::release();
            (soon.is_some(), (&mut both).now_or_never().is_some())
        }
    });
    assert_eq!(
        d.after,
        (false, true),
        "both ended once the rule was answered"
    );
    let expected = [
        ("GET", "/policies"),
        ("POST", "/policies"),
        ("POST", "/permissions"),
        ("GET", "/permissions"),
        ("DELETE", "/permissions/5"),
        ("GET", "/policies"),
        ("DELETE", "/policies/9"),
    ];
    assert_eq!(
        d.asked,
        asked(&expected),
        "the removal waits, and takes the new rule too"
    );
    assert!(d.errors.is_empty(), "{:?}", d.errors);
}
