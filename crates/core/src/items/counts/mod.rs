//! The counts a list answer can carry (`count=all,matching,estimate`): one module per count in this folder, each with
//! `pub static ENTRY` of a type that implements [`CountSpec`]; the list is generated from the folder (`headla-registry-build`),
//! so a new count is a new file here (and one in `headla-db` with its SQL) and edits no existing one.

use crate::registry::{Entry, Registry};
use std::sync::OnceLock;

/// A count of a list.
pub trait CountSpec: Entry {
    /// What it counts, in a few words.
    fn meaning(&self) -> &'static str;

    /// Is it one of the counts `count=*` asks for? An estimate is not: `*` stays the exact counts.
    fn in_star(&self) -> bool {
        true
    }
}

include!(concat!(env!("OUT_DIR"), "/counts.rs"));

/// The built-in counts, as a registry of their own.
pub fn builtin() -> Registry<dyn CountSpec> {
    Registry::new(entries())
}

/// The built-in counts as one shared value.
pub fn shared() -> &'static Registry<dyn CountSpec> {
    static SHARED: OnceLock<Registry<dyn CountSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}
