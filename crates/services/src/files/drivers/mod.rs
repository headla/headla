//! The storage drivers of the files (issue #290): where the bytes are kept. One module per driver in this folder, each with `pub static
//! ENTRY` of a type that implements [`DriverKind`]; the list is generated from the folder (`headla-registry-build`), so a new driver is a
//! new file and edits no existing one. A driver names the variables it reads, builds its [`Storage`] from their values and refuses what it
//! cannot use; `HEADLA_FILES_DRIVER` picks one (`choice`).

use super::storage::Storage;
use headla_core::files::Limits;
use headla_core::transport::Allowed;
use headla_core::{Entry, Registry};
use std::collections::BTreeMap;
use std::sync::Arc;

include!(concat!(env!("OUT_DIR"), "/drivers.rs"));

/// The values of the variables that are set: the name of the variable to its value (never printed: it can be a secret).
pub type Values = BTreeMap<&'static str, String>;

/// What every driver is built with besides its own variables: the plain-text addresses the operator allowed and the limits of an
/// upload. A driver never refuses a file it kept for being over these limits: they may have been lowered since. The one exception is a
/// store that sends a whole file for each part of it: the `s3` driver reads such a file up to the upload limit, or 256 MiB when that is more.
#[derive(Debug, Clone, Default)]
pub struct Given {
    pub allowed: Allowed,
    pub limits: Limits,
}

/// A variable a driver reads, made with [`variable`] or [`secret`].
#[derive(Debug, Clone, Copy)]
pub struct Variable {
    pub name: &'static str,
    /// What it is.
    pub about: &'static str,
    /// It holds a secret, so it can also be read from the file that `<name>_FILE` names.
    pub secret: bool,
}

/// The declaration of a variable that holds no secret.
pub const fn variable(name: &'static str, about: &'static str) -> Variable {
    Variable {
        name,
        about,
        secret: false,
    }
}

/// The declaration of a variable that holds a secret.
pub const fn secret(name: &'static str, about: &'static str) -> Variable {
    Variable {
        name,
        about,
        secret: true,
    }
}

/// A built driver, how to name another place for it, and a warning about what was accepted that is weaker than it should be.
pub struct Built {
    pub storage: Arc<dyn Storage>,
    pub warning: Option<String>,
    /// How the operator gives a project a place of its own here: what the start says when the place holds the files of another project.
    pub own_place: &'static str,
}

impl std::fmt::Debug for Built {
    /// The warning; the driver names only its type.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Built")
            .field("warning", &self.warning)
            .finish_non_exhaustive()
    }
}

/// A kind of driver: its id is the value of `HEADLA_FILES_DRIVER` that picks it.
pub trait DriverKind: Entry {
    /// One sentence on where the driver keeps the bytes.
    fn about(&self) -> &'static str;

    /// The variables the driver reads.
    fn variables(&self) -> &'static [Variable];

    /// The driver from the values of its variables, or why it cannot be built (a missing value, an address that would send the files
    /// unencrypted to another machine).
    fn build(&self, values: &Values, given: &Given) -> Result<Built, String>;
}

/// The built-in drivers.
pub fn builtin() -> Registry<dyn DriverKind> {
    Registry::new(entries())
}
