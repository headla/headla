//! Self-test steps, grouped by domain (`steps/<domain>/`, the same names as on every other layer, plus `ui` for the
//! admin's shell and components). Each file registers the steps it defines: a `STEPS` list ([`StepInfo`]) for a step that `plan.rs` or
//! `runner.rs` calls, or an `AUTO` list ([`Auto`]) for a step that carries its own `run` and is called by the registry. The modules and the
//! lists are written from the files at build time (`headla-registry-build`, see `build.rs`), so a new step is a new file and nothing central
//! is edited (issue #295). The list of all steps, the ones that need the server in the process, and the order they run in come from there.

mod auto;

pub(crate) use auto::auto_step;
pub use auto::{run_autos, Auto, Ctx, Done, BROWSER_BELOW};

include!(concat!(env!("OUT_DIR"), "/steps_domains.rs"));

/// What a step file of the browser and the API uses, in one import (issue #530): `use crate::steps::prelude::*;`.
pub(crate) mod prelude {
    pub(crate) use super::StepInfo;
    pub(crate) use crate::driver::Admin;
    pub(crate) use crate::report::Report;
    pub(crate) use crate::target::{Request, Target};
    pub(crate) use serde_json::{json, Value};
}

/// A step of the self-test, registered where it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepInfo {
    /// The name in the report.
    pub name: &'static str,
    /// Where it stands in a run: the browser steps first, in the order they are tried, then the others.
    pub at: u16,
    /// Does it need the server in the process (it is skipped against a URL)?
    pub local_only: bool,
}

impl StepInfo {
    /// A step named `name` at `at`, on any target (issue #530: one line in a step file, not a copied block).
    pub const fn new(name: &'static str, at: u16) -> Self {
        Self {
            name,
            at,
            local_only: false,
        }
    }

    /// A step like [`StepInfo::new`] that needs the server in the process, so it runs only when there is one.
    pub const fn local(name: &'static str, at: u16) -> Self {
        Self {
            local_only: true,
            ..Self::new(name, at)
        }
    }
}

/// Every step of every domain, in the order they run: the ones that are listed in `STEPS` and the ones that carry their own `run`.
pub fn all() -> Vec<&'static StepInfo> {
    let mut all = registered();
    all.extend(registered_autos().into_iter().map(|a| &a.info));
    all.sort_by_key(|s| (s.at, s.name));
    all
}

/// The names of every step, in the order they run.
pub fn names() -> Vec<&'static str> {
    all().iter().map(|s| s.name).collect()
}

/// The steps that need the server in the process.
pub fn local_only() -> Vec<&'static str> {
    all()
        .iter()
        .filter(|s| s.local_only)
        .map(|s| s.name)
        .collect()
}

/// The steps of the browser, in the order they are tried (the others come after them).
pub fn browser_names() -> Vec<&'static str> {
    all()
        .iter()
        .filter(|s| s.at < BROWSER_BELOW)
        .map(|s| s.name)
        .collect()
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
