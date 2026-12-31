//! Generates the list of the built-in email templates from their folder: every folder in `src/templates/builtin`
//! with a `mod.rs` is an entry.

use headla_registry_build::{run, Folder};

fn main() {
    run(&[Folder {
        name: "templates",
        dir: "src/templates/builtin",
        entry_trait: "crate::templates::TemplateSpec",
        rules_trait: None,
    }]);
}
