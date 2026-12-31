//! Tests of the list of steps: the 54 names the report has always had, once each, the order the browser steps
//! are tried in, the steps that need the server in the process, and the folder each step is defined in.

use super::*;
use std::collections::BTreeSet;

/// The first 37 names of the report before the steps were registered where they are defined: the browser steps that were
/// tried in this order, after "signin" (issue #530: written once for both lists below).
const SHARED: [&str; 37] = [
    "login",
    "cookie",
    "move",
    "act",
    "hud",
    "routes",
    "table",
    "layout",
    "header",
    "icons",
    "user",
    "details",
    "tooltip",
    "badges",
    "page-size",
    "status-keys",
    "date-range",
    "typed-date",
    "pin",
    "popover",
    "shift",
    "sticky",
    "axe-light",
    "axe-dark",
    "keyboard",
    "permissions",
    "titles",
    "skip-link",
    "live-region",
    "control-dropdown",
    "control-markdown",
    "control-tags",
    "control-rich-text",
    "format-badge",
    "format-relative-date",
    "field-editor",
    "appearance",
];

/// The other 17 names of the report then.
const THE_54_REST: [&str; 17] = [
    "signin",
    "tokens",
    "queue",
    "jobs",
    "invite",
    "reset",
    "email",
    "sessions",
    "twofactor",
    "api",
    "problems",
    "settings",
    "storage",
    "cache",
    "setup",
    "admin",
    "access",
];

/// The browser steps that were tried after [`SHARED`].
const BROWSER_TAIL: [&str; 8] = [
    "tokens",
    "jobs",
    "invite",
    "reset",
    "email",
    "sessions",
    "twofactor",
    "admin",
];

/// The 54 names of the report before the steps were registered where they are defined.
fn the_54() -> Vec<&'static str> {
    let all: Vec<&str> = SHARED.iter().chain(THE_54_REST.iter()).copied().collect();
    assert_eq!(all.len(), 54);
    all
}

/// The browser steps, in the order they were tried: "signin", the shared names, then the tail.
fn browser() -> Vec<&'static str> {
    let all: Vec<&str> = ["signin"]
        .iter()
        .chain(SHARED.iter())
        .chain(BROWSER_TAIL.iter())
        .copied()
        .collect();
    assert_eq!(all.len(), 46);
    all
}

/// The steps there were when the lists of steps began to be written by the build (issue #295; they were added by the issues 195, 209, 197, 4, 217,
/// 125, 202, 2, 124, 222, 21, 127, 253, 254, 255, 26 and 276). A step added after that is a new file and is not named here: the tests below
/// ask that these are all still there, and that every name is there once, and they do not list what comes after.
const ADDED: [&str; 20] = [
    "phone",
    "phone-setup",
    "brand",
    "relation-view",
    "data-model",
    "relation-fields",
    "one-to-one",
    "sign-in-methods",
    "rename",
    "themes",
    "indexes",
    "languages",
    "sign-in-providers",
    "decimals",
    "typed-entry",
    "unsaved-changes",
    "versions-ui",
    "item-versions",
    "item-header",
    "control-radio-clear",
];

/// The steps that call the API (and need no browser) that there were then, in the order they run.
const THE_REST: [&str; 10] = [
    "queue",
    "api",
    "problems",
    "settings",
    "item-versions",
    "storage",
    "cache",
    "setup",
    "access",
    "phone-setup",
];

/// The steps that needed the server in the process then.
const THE_LOCAL: [&str; 11] = [
    "storage",
    "cache",
    "access",
    "setup",
    "queue",
    "jobs",
    "invite",
    "reset",
    "email",
    "phone-setup",
    "sign-in-providers",
];

#[test]
fn the_report_has_the_54_names_it_always_had_and_the_ones_added_since_once_each() {
    let names = names();
    let set: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(set.len(), names.len(), "a step is registered twice");
    for name in the_54().iter().chain(ADDED.iter()) {
        assert!(set.contains(name), "the step {name} is not registered");
    }
    assert!(names.len() >= 54 + ADDED.len());
}

#[test]
fn the_steps_that_carry_their_own_run_are_in_the_list_with_the_others() {
    let autos: Vec<&str> = registered_autos().iter().map(|a| a.info.name).collect();
    assert!(
        autos.contains(&"item-header") && autos.contains(&"item-versions"),
        "{autos:?}"
    );
    for name in autos {
        assert!(names().contains(&name), "{name}");
        assert!(
            !registered().iter().any(|s| s.name == name),
            "{name} is listed twice"
        );
    }
}

#[test]
fn every_step_is_named_in_lower_case_with_dashes_and_the_list_is_in_the_order_they_run() {
    let all = all();
    for s in &all {
        let ok = !s.name.is_empty()
            && s.name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        assert!(ok, "the step name {:?}", s.name);
    }
    assert!(all
        .windows(2)
        .all(|w| (w[0].at, w[0].name) <= (w[1].at, w[1].name)));
}

#[test]
fn the_browser_steps_are_tried_in_their_old_order_and_the_others_follow() {
    let old: Vec<&str> = browser_names()
        .into_iter()
        .filter(|n| the_54().contains(n))
        .collect();
    assert_eq!(old, browser());
    assert!(browser_names().contains(&"phone") && browser_names().contains(&"brand"));
    let rest: Vec<&str> = names()
        .into_iter()
        .filter(|n| !browser_names().contains(n))
        .collect();
    let old: Vec<&str> = rest
        .iter()
        .copied()
        .filter(|n| THE_REST.contains(n))
        .collect();
    assert_eq!(old, THE_REST, "{rest:?}");
}

#[test]
fn the_steps_that_need_the_server_in_the_process_are_the_ones_there_were_and_what_has_been_added_since(
) {
    let local = local_only();
    for name in THE_LOCAL {
        assert!(
            local.contains(&name),
            "{name} no longer needs the server in the process: {local:?}"
        );
    }
}

#[test]
fn a_step_made_with_new_runs_on_any_target_and_one_made_with_local_needs_the_server() {
    assert_eq!(
        StepInfo::new("decimals", 395),
        StepInfo {
            name: "decimals",
            at: 395,
            local_only: false,
        }
    );
    assert_eq!(
        StepInfo::local("storage", 610),
        StepInfo {
            name: "storage",
            at: 610,
            local_only: true,
        }
    );
}
