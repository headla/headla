//! Message templates: a plain-text version (its first line is `Subject: …`) and an HTML version, with `{{name}}`
//! places for the variables. The built-in templates are a registry (`builtin/`: one folder per template with its
//! id, its variables and its English files); a [`TemplateStore`] says where a source comes from, and
//! [`Templates`] asks its stores in order: a folder of files named like `invite.de.txt` (`headla_core::valid_language`
//! codes) replaces the built-in text, per language, so the texts can be edited and translated without a new build.

pub mod builtin;
mod render;
mod spec;
mod store;

pub use render::{Rendered, Templates};
pub use spec::TemplateSpec;
pub use store::{BuiltinStore, FileStore, TemplateStore};

#[cfg(test)]
#[path = "templates_tests.rs"]
mod tests;
