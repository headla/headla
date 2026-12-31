//! The sinks of the log export: how the entries leave Headla. One module per sink in this folder, each with
//! `pub static ENTRY` of a type that implements `SinkKind`; the list is generated from the folder
//! (`headla-registry-build`), so a new sink is a new file and edits no existing one.

use crate::activity::export::SinkKind;
use headla_core::Registry;

include!(concat!(env!("OUT_DIR"), "/sinks.rs"));

/// The built-in sinks, as a registry of their own (file, webhook).
pub fn builtin() -> Registry<dyn SinkKind> {
    Registry::new(entries())
}
