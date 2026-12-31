//! Which driver keeps the bytes (issue #290), chosen at start: `HEADLA_FILES_DRIVER` names a driver of the registry (`drivers`, `local`
//! when it is not set), and [`StorageChoice::collect`] reads it and every variable every driver names, so the code that reads the
//! environment names no driver and no variable of one. The driver builds itself from its values and refuses what it cannot use. A value
//! is never printed: a variable can hold a secret.

use super::drivers::{builtin, Built, DriverKind, Given, Values};
use headla_core::Registry;

/// The variable that names the driver.
pub const DRIVER: &str = "HEADLA_FILES_DRIVER";
/// The driver when none is named.
pub const DEFAULT_DRIVER: &str = "local";

/// The driver the operator named and the values of the variables of every driver.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct StorageChoice {
    driver: Option<String>,
    values: Values,
}

impl std::fmt::Debug for StorageChoice {
    /// The driver and the names of the variables that are set, never their values.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StorageChoice")
            .field("driver", &self.driver())
            .field("set", &self.values.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// A value that is not blank, trimmed.
fn given(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The name of a variable of a driver of `registry`, as the driver spells it.
fn known(registry: &Registry<dyn DriverKind>, name: &str) -> Option<&'static str> {
    registry
        .all()
        .iter()
        .flat_map(|kind| kind.variables())
        .map(|v| v.name)
        .find(|v| *v == name)
}

impl StorageChoice {
    /// The driver and the variables of every built-in driver, read with `read` (the environment, in the server), the ones that hold a
    /// secret with `read_secret` (the environment or a file).
    pub fn collect(
        read: impl Fn(&str) -> Option<String>,
        read_secret: impl Fn(&str) -> Option<String>,
    ) -> StorageChoice {
        let registry = builtin();
        let values = registry
            .all()
            .iter()
            .flat_map(|kind| kind.variables())
            .filter_map(|v| {
                let value = if v.secret {
                    read_secret(v.name)
                } else {
                    read(v.name)
                };
                Some((v.name, given(value)?))
            })
            .collect();
        StorageChoice {
            driver: given(read(DRIVER)),
            values,
        }
    }

    /// The id of the driver (`local` when none is named).
    pub fn driver(&self) -> &str {
        self.driver.as_deref().unwrap_or(DEFAULT_DRIVER)
    }

    /// The value of a variable of a driver, when it is set.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// The choice with `name` set to `value` (what the self-test does to point a run at its own store); a name no driver reads is left out.
    pub fn with(mut self, name: &str, value: &str) -> StorageChoice {
        if let Some(name) = known(&builtin(), name) {
            self.values.insert(name, value.to_string());
        }
        self
    }

    /// The driver, built with what it is `given`, with a warning about what was accepted that is weaker than it should be; or why it
    /// cannot be built.
    pub fn build(&self, given: &Given) -> Result<Built, String> {
        let registry = builtin();
        let kind = registry.get(self.driver()).ok_or_else(|| {
            let ids: Vec<&str> = registry.ids().collect();
            format!(
                "{DRIVER} is {:?}, which is not a driver: use one of {}",
                self.driver(),
                ids.join(", ")
            )
        })?;
        kind.build(&self.values, given)
    }
}

#[cfg(test)]
#[path = "choice_tests.rs"]
mod tests;
