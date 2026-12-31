//! Which of the steps that carry their own `run` are due: the browser ones with a browser and the others without, in the order of their `at`, and
//! the ones that need the server in the process only when there is one.

use super::*;

fn skip<'a>(_: Ctx<'a>, _: &'a mut Report) -> Done<'a> {
    Box::pin(async {})
}

/// A step made the way a step file makes it: [`Auto::new`], or [`Auto::local`] for one that needs the server in the process.
fn auto(name: &'static str, at: u16, local_only: bool) -> &'static Auto {
    let made = if local_only {
        Auto::local(name, at, skip)
    } else {
        Auto::new(name, at, skip)
    };
    assert_eq!(
        (made.info.name, made.info.at, made.info.local_only),
        (name, at, local_only)
    );
    Box::leak(Box::new(made))
}

fn names(list: &[&'static Auto]) -> Vec<&'static str> {
    list.iter().map(|a| a.info.name).collect()
}

#[test]
fn a_browser_step_is_due_with_a_browser_and_an_api_step_without_one() {
    let all = vec![
        auto("api-b", 520, false),
        auto("page", 399, false),
        auto("api-a", 510, false),
    ];
    assert_eq!(names(&due(all.clone(), true, true)), ["page"]);
    assert_eq!(
        names(&due(all, false, true)),
        ["api-a", "api-b"],
        "in the order of their `at`"
    );
}

#[test]
fn a_step_that_needs_the_server_in_the_process_waits_for_one() {
    let all = vec![auto("local", 400, true), auto("remote", 401, false)];
    assert_eq!(names(&due(all.clone(), true, false)), ["remote"]);
    assert_eq!(names(&due(all, true, true)), ["local", "remote"]);
}

#[test]
fn steps_with_the_same_at_run_in_the_order_of_their_names_whatever_the_order_they_were_found_in() {
    let first = vec![auto("zeta", 400, false), auto("alpha", 400, false)];
    let second = vec![auto("alpha", 400, false), auto("zeta", 400, false)];
    assert_eq!(names(&due(first, true, true)), ["alpha", "zeta"]);
    assert_eq!(names(&due(second, true, true)), ["alpha", "zeta"]);
}

#[test]
fn the_browser_boundary_is_the_one_the_list_of_steps_uses() {
    let at = |at| names(&due(vec![auto("x", at, false)], true, true)).len();
    assert_eq!((at(BROWSER_BELOW - 1), at(BROWSER_BELOW)), (1, 0));
}

mod written {
    crate::steps::auto_step!("written", 400, |c, r| {
        r.record("written", c.admin.is_none(), c.base);
    });
}

mod written_local {
    crate::steps::auto_step!(local "written-local", 536, |_c, _r| {});
}

/// A new test, not an extension of `a_step_that_needs_the_server_in_the_process_waits_for_one` (the closest): that one and the
/// others here only order steps with an empty `run`; this one runs the body a step file writes with [`auto_step!`].
#[tokio::test]
async fn a_step_written_with_the_macro_is_listed_as_written_and_runs_its_body() {
    let (step, local) = (&written::AUTO[0], &written_local::AUTO[0]);
    assert_eq!(
        (step.info.name, step.info.at, step.info.local_only),
        ("written", 400, false)
    );
    assert_eq!(
        (local.info.name, local.info.at, local.info.local_only),
        ("written-local", 536, true)
    );
    let target = Target::Remote("http://127.0.0.1:9".into());
    let ctx = Ctx {
        admin: None,
        target: &target,
        base: "http://admin.test",
    };
    let mut report = Report::default();
    (step.run)(ctx, &mut report).await;
    let seen: Vec<_> = report
        .steps
        .iter()
        .map(|s| (s.name.as_str(), s.passed, s.detail.as_str()))
        .collect();
    assert_eq!(seen, [("written", true, "http://admin.test")]);
}
