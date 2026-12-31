//! Writes the lists of the self-test steps from the files of `src/steps`: every file of a domain is a module, and the ones that say
//! `pub const STEPS`, `pub const AUTO` or `auto_step!(` are the steps, so a new step is a new file and no list is edited (issue #295).
//! It also writes the list of the checks every control goes through (`steps/presentation/control_check/checks`, issue #270): a new
//! check is a new file.

use headla_registry_build::{run, Folder};

fn main() {
    headla_registry_build::steps::run_steps("src/steps");
    run(&[Folder {
        name: "control_checks",
        dir: "src/steps/presentation/control_check/checks",
        entry_trait: "crate::steps::presentation::control_check::Check",
        rules_trait: None,
    }]);
}
