//! The registry of the checks and the scripts of the controls agree (issue #270): a check a script leaves out exists, and a check it
//! keeps has what it needs, so a new control gets every check unless its script says why not.
//!
//! A file of its own: the closest tests, `script_tests.rs` of `headla-core`, cannot see the checks (the core does not know the
//! self-test).

use super::*;

#[test]
fn there_are_checks_with_one_id_each() {
    let all = checks();
    assert!(all.all().len() >= 12, "{:?}", all.ids().collect::<Vec<_>>());
    assert!(all.duplicate_ids().is_empty());
    for id in ["click-type", "retype", "change", "clear", "names", "paste", "invalid", "keyboard", "drag", "touch", "round-trip", "unsaved", "early", "steady", "steady-phone", "refused", "refused-phone", "feel", "targets"] {
        assert!(all.get(id).is_some(), "no check {id}");
    }
}

#[test]
fn a_check_left_out_is_a_check() {
    let all = checks();
    for c in controls::rules_shared().all() {
        for (id, _) in c.script().skip {
            assert!(all.get(id).is_some(), "{} leaves out {id}, which is not a check", c.id());
        }
    }
}

#[test]
fn a_check_kept_has_what_it_needs() {
    for c in controls::rules_shared().all() {
        let s = c.script();
        for check in checks().all() {
            if s.skipped(check.id()).is_none() {
                if let Err(need) = check.needs(&s) {
                    panic!("{} keeps the check {} but has no {need}: leave it out with a reason", c.id(), check.id());
                }
            }
        }
    }
}

#[test]
fn only_a_control_that_says_it_is_a_scale_is_dragged() {
    let all = checks();
    let drag = all.get("drag").expect("a drag check");
    let dragged: Vec<_> = controls::rules_shared().all().iter().filter(|c| drag.not_for(&c.script()).is_none()).map(|c| c.id()).collect();
    assert_eq!(dragged, ["slider"]);
}

// The closest test is the one above, about the scale; the two checks say in their own way which controls they are for.
#[test]
fn every_picker_of_a_related_item_is_opened_early() {
    let all = checks();
    let early = all.get("early").expect("a check of a picker opened early");
    for id in ["relation", "tag-picker", "linked-item"] {
        let control = controls::rules_shared().get(id).expect("a picker");
        assert_eq!(early.not_for(&control.script()), None, "{id}");
    }
    let text = controls::rules_shared().get("text").expect("the text control");
    assert!(early.not_for(&text.script()).is_some());
}
