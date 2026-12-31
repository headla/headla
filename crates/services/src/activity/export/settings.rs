//! What the operator asked for, by sink. Each sink names the variables it reads (`SinkKind::options`, the key of an option is the
//! name of the variable); `Settings::collect` reads the variables of every sink in the registry and keeps their values under the id of
//! the sink, and the sink builds itself from them and checks them. Nothing here names a sink or a variable, so a new sink is a new
//! module in `sinks/` and edits neither this file nor the code that reads the environment. A value is never printed.

use super::sinks;
use super::{Sink, SinkKind};
use headla_core::presentation::{option, OptionKind, OptionSpec};
use headla_core::transport::Allowed;
use headla_core::Registry;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The declaration of a variable that holds a secret, for the options of a sink: it is read from the variable `key` or from the file
/// that `<key>_FILE` names.
pub const fn secret(key: &'static str, label: &'static str) -> OptionSpec {
    OptionSpec {
        secret: true,
        ..option(key, label, OptionKind::Text)
    }
}

/// The values of the variables of one sink: the name of the variable to its value. A blank value is not set.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Values(BTreeMap<&'static str, String>);

impl Values {
    /// The value of a variable, when it is set.
    pub fn get(&self, variable: &str) -> Option<&str> {
        self.0.get(variable).map(String::as_str)
    }

    /// Is no variable of the sink set?
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for Values {
    /// The names of the variables that are set, never their values (a variable can hold a secret).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

/// What the operator asked for: the values of the variables of each sink, under the id of the sink.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Settings {
    by_sink: BTreeMap<String, Values>,
}

impl std::fmt::Debug for Settings {
    /// Names only (see [`Values`]).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.by_sink.iter()).finish()
    }
}

/// A value that is not blank, trimmed.
fn set(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

impl Settings {
    /// The values of the variables every built-in sink names, read with `read` (the environment, in the server), the ones that hold a
    /// secret with `read_secret` (the environment or a file).
    pub fn collect(
        read: impl Fn(&str) -> Option<String>,
        read_secret: impl Fn(&str) -> Option<String>,
    ) -> Settings {
        Settings::collect_from(&sinks::builtin(), read, read_secret)
    }

    /// [`collect`](Settings::collect) for the sinks of `registry`.
    pub fn collect_from(
        registry: &Registry<dyn SinkKind>,
        read: impl Fn(&str) -> Option<String>,
        read_secret: impl Fn(&str) -> Option<String>,
    ) -> Settings {
        let value = |o: &OptionSpec| {
            set(if o.secret {
                read_secret(o.key)
            } else {
                read(o.key)
            })
        };
        let by_sink = registry
            .all()
            .iter()
            .map(|kind| {
                let values = kind
                    .options()
                    .iter()
                    .filter_map(|o| Some((o.key, value(o)?)))
                    .collect();
                (kind.id().to_string(), Values(values))
            })
            .collect();
        Settings { by_sink }
    }

    /// The values of the sink `id` (none are set for a sink that is not known).
    pub fn values(&self, id: &str) -> &Values {
        static NONE: Values = Values(BTreeMap::new());
        self.by_sink.get(id).unwrap_or(&NONE)
    }

    /// Is a sink on?
    pub fn enabled(&self) -> bool {
        self.enabled_in(&sinks::builtin())
    }

    pub fn enabled_in(&self, registry: &Registry<dyn SinkKind>) -> bool {
        !self.sinks_in(registry).is_empty()
    }

    /// The names of the sinks that are on (the keys of their offsets).
    pub fn names(&self) -> Vec<String> {
        self.names_in(&sinks::builtin())
    }

    pub fn names_in(&self, registry: &Registry<dyn SinkKind>) -> Vec<String> {
        self.on(registry)
            .map(|(kind, _)| kind.id().to_string())
            .collect()
    }

    /// The sinks that are on, in the order of the registry.
    pub fn sinks(&self) -> Vec<Arc<dyn Sink>> {
        self.sinks_in(&sinks::builtin())
    }

    pub fn sinks_in(&self, registry: &Registry<dyn SinkKind>) -> Vec<Arc<dyn Sink>> {
        self.on(registry).map(|(_, sink)| sink).collect()
    }

    fn on<'a>(
        &'a self,
        registry: &'a Registry<dyn SinkKind>,
    ) -> impl Iterator<Item = (&'static dyn SinkKind, Arc<dyn Sink>)> + 'a {
        registry
            .all()
            .iter()
            .filter_map(|kind| Some((*kind, kind.build(self.values(kind.id()))?)))
    }

    /// What is wrong with the settings (the first sink that finds something wrong says so), or a warning about what was accepted
    /// that is weaker than it should be (the warnings of the sinks, one after the other).
    pub fn check(&self, allowed: &Allowed) -> Result<Option<String>, String> {
        self.check_in(&sinks::builtin(), allowed)
    }

    pub fn check_in(
        &self,
        registry: &Registry<dyn SinkKind>,
        allowed: &Allowed,
    ) -> Result<Option<String>, String> {
        let mut warnings = vec![];
        for kind in registry.all() {
            if let Some(warning) = kind.check(self.values(kind.id()), allowed)? {
                warnings.push(warning);
            }
        }
        Ok((!warnings.is_empty()).then(|| warnings.join(" ")))
    }
}

/// What an input for a variable is, in words.
fn input(kind: OptionKind) -> &'static str {
    match kind {
        OptionKind::Int => "whole number",
        OptionKind::Number => "number",
        OptionKind::Bool(_) => "switch",
        _ => "text",
    }
}

/// `docs/reference/log-export.md`: one heading for each sink of `registry` with what it is and the variables it reads. Written from
/// the registry (a test compares the checked-in page with this text), so a new sink is documented by its own module.
pub fn reference_page(registry: &Registry<dyn SinkKind>) -> String {
    let mut out = String::from(
        "# Log export sinks\n\nGenerated from the sink registry (`crates/services/src/activity/export/sinks`): do not edit by hand.\nA sink is a place the log export sends the activity list and the security events to ([security/logging.md](../security/logging.md)); each one names the variables it reads, and a variable that is not set is off. With no sink set nothing is sent.\nRun `cargo test -p headla-services --test log_export_reference -- --ignored bless` after adding or changing a sink.\n\n",
    );
    for kind in registry.all() {
        out.push_str(&format!("## {}\n\n{}\n\n", kind.id(), kind.about()));
        out.push_str("| Variable | What it is | Input |\n|---|---|---|\n");
        for o in kind.options() {
            out.push_str(&format!(
                "| `{}` | {} | {} |\n",
                o.key,
                o.label,
                if o.secret {
                    format!("text, or a file named in `{}_FILE`", o.key)
                } else {
                    input(o.kind).to_string()
                }
            ));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
