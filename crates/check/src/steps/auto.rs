//! Steps that carry their own `run` (issue #295). A step file that says `pub const AUTO: &[Auto]` is found by the build (`headla-registry-build`)
//! and run by [`run_autos`] in the order of its `at`: a browser step (`at` below [`BROWSER_BELOW`]) in the browser of the main run, after the
//! steps that `plan.rs` names, the others (the ones that only call the API) after the browser has closed. So adding a step edits no list, no
//! `plan.rs` and no `runner.rs`: two issues that each add one never touch the same line.

use super::StepInfo;
use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use std::future::Future;
use std::pin::Pin;

/// A step with an `at` below this runs in the browser (the others call the API).
pub const BROWSER_BELOW: u16 = 500;

/// What a step is given: the browser (none for a step that only calls the API), the target, and the address of the admin.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub admin: Option<&'a Admin>,
    pub target: &'a Target,
    /// The address of the admin, for a step that opens a browser of its own.
    #[allow(dead_code)]
    pub base: &'a str,
}

/// What a step returns: it records its own result in the report.
pub type Done<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// How a step is run.
pub type Run = for<'a> fn(Ctx<'a>, &'a mut Report) -> Done<'a>;

/// A step that comes with the way to run it.
#[derive(Clone, Copy)]
pub struct Auto {
    pub info: StepInfo,
    pub run: Run,
}

impl Auto {
    /// A step named `name` at `at`, run by `run`, on any target (issue #503: one line in a step file, not a copied block).
    pub const fn new(name: &'static str, at: u16, run: Run) -> Self {
        Self {
            info: StepInfo {
                name,
                at,
                local_only: false,
            },
            run,
        }
    }

    /// A step like [`Auto::new`] that needs the server in the process, so it runs only when there is one.
    pub const fn local(name: &'static str, at: u16, run: Run) -> Self {
        let step = Self::new(name, at, run);
        Self {
            info: StepInfo {
                local_only: true,
                ..step.info
            },
            ..step
        }
    }
}

/// The `AUTO` list of a step file, written as `crate::steps::auto_step!("name", at, |c, r| { body });` (or
/// `auto_step!(local "name", ...)` for a step that needs the server in the process): the body runs with the [`Ctx`] `c` and
/// the [`Report`] `r`, so a step file holds its body and no copy of the wrapper around it (issue #503). The registry finds
/// the file by the name of this macro (`headla-registry-build`).
macro_rules! auto_step {
    (local $name:literal, $at:literal, |$c:pat_param, $r:pat_param| $body:block) => {
        $crate::steps::auto_step!(@local $name, $at, |$c, $r| $body);
    };
    ($name:literal, $at:literal, |$c:pat_param, $r:pat_param| $body:block) => {
        $crate::steps::auto_step!(@new $name, $at, |$c, $r| $body);
    };
    (@$make:ident $name:literal, $at:literal, |$c:pat_param, $r:pat_param| $body:block) => {
        /// The step this file defines: it carries its own `run`, so no list names it (issue #295).
        pub const AUTO: &[$crate::steps::Auto] = {
            fn auto_step_run<'a>(
                $c: $crate::steps::Ctx<'a>,
                $r: &'a mut $crate::report::Report,
            ) -> $crate::steps::Done<'a> {
                Box::pin(async move $body)
            }
            &[$crate::steps::Auto::$make($name, $at, auto_step_run)]
        };
    };
}
pub(crate) use auto_step;

/// The steps to run now, in the order of their `at` (and of their names for the same `at`): the browser steps when there is a browser, the
/// others when there is not; a step that needs the server in the process only when there is one.
pub fn due(mut all: Vec<&'static Auto>, browser: bool, local: bool) -> Vec<&'static Auto> {
    all.retain(|a| (a.info.at < BROWSER_BELOW) == browser && (local || !a.info.local_only));
    all.sort_by_key(|a| (a.info.at, a.info.name));
    all
}

/// Run the steps that are due and that the run wants: with `admin` the browser ones, without it the others.
pub async fn run_autos(admin: Option<&Admin>, target: &Target, base: &str, r: &mut Report) {
    let ctx = Ctx {
        admin,
        target,
        base,
    };
    for auto in due(
        super::registered_autos(),
        admin.is_some(),
        target.local().is_some(),
    ) {
        if r.wants(auto.info.name) {
            if let Some(admin) = admin {
                admin.start_again().await;
            }
            (auto.run)(ctx, r).await;
        }
    }
}

#[cfg(test)]
#[path = "auto_tests.rs"]
mod tests;
