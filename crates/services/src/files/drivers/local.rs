//! The `local` driver (the default): the bytes in a folder of this machine's disk, `HEADLA_FILES_DIR` (`headla-files` next to where the
//! server runs when it is not set).

use super::{variable, Built, DriverKind, Given, Values, Variable};
use crate::files::local::LocalDisk;
use std::sync::Arc;

headla_core::registry_entry! {
    /// The local-disk driver.
    Local: "local", order 10
}

/// The variable of the folder.
pub const DIR: &str = "HEADLA_FILES_DIR";
/// The folder when none is named.
const DEFAULT_DIR: &str = "headla-files";

impl DriverKind for Local {
    fn about(&self) -> &'static str {
        "A folder of this machine's disk, one file per key. A second server, or a server that can lose its disk, cannot share it."
    }

    fn variables(&self) -> &'static [Variable] {
        const { &[variable(DIR, "The folder the files are kept in (default `headla-files`)")] }
    }

    fn build(&self, values: &Values, _: &Given) -> Result<Built, String> {
        let dir = values.get(DIR).map_or(DEFAULT_DIR, String::as_str);
        let disk = LocalDisk::new(dir);
        let warning = disk.open_to_others().map(|rights| {
            format!(
                "other accounts of this machine have rights on the folder of the files, {dir} ({rights}), which {DIR} names: set its \
                 rights to 0700 unless they need them"
            )
        });
        Ok(Built {
            storage: Arc::new(disk),
            warning,
            own_place: "another folder in HEADLA_FILES_DIR",
        })
    }
}
