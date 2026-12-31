//! The registry entry of a control or a format, written once (issue #532): the unit struct, its `pub static ENTRY`, its id
//! and order ([`Entry`](crate::registry::Entry)), what a person reads about it ([`ControlSpec`](super::ControlSpec) or
//! [`FormatSpec`](super::FormatSpec)) and how its options are normalised ([`ControlRules`](super::ControlRules) or
//! [`FormatRules`](super::FormatRules)). A control or format module then holds only what makes it different: its typed
//! options, their checks, the `OPTIONS` table the entry describes them with, and its tests. Each entry stays its own module.
//! [`prelude`] holds the names those modules use.

/// The names the control and format modules use, so a module imports them in one line.
pub mod prelude {
    pub use crate::model::FieldType as T;
    pub use crate::presentation::blocks::*;
    pub use crate::presentation::options::{normal, normal_with, short, within, Check};
    pub use crate::presentation::palette::check_colors;
    pub use crate::presentation::spec::{option, FieldCtx, OptionKind, OptionSpec};
    /// What the tests of a module call: the entry's traits, the [`CleanEnv`](crate::presentation::CleanEnv) and `json!`.
    #[cfg(test)]
    pub use crate::presentation::spec::{
        CleanEnv, ControlRules, ControlSpec, FormatRules, FormatSpec,
    };
    pub use serde::{Deserialize, Serialize};
    #[cfg(test)]
    pub use serde_json::json;
    pub use serde_json::Value;
}

/// The entry of a control. The module's `OPTIONS` table describes its options. `rank` is
/// [`ControlSpec::default_rank`](super::ControlSpec::default_rank); `choices` and `list` say that it picks from the choices
/// of the field and that its value is a list of words, `time_of_day` that it is only a time of day (all false when left out); `normalize` and `check` (optional: a
/// function or a closure of the value, the options, the field and the [`CleanEnv`](super::CleanEnv)) are its
/// [`ControlRules`](super::ControlRules).
macro_rules! control_entry {
    ($($entry:tt)*) => {
        $crate::presentation::entry::entry_of!(ControlSpec, ControlRules, $($entry)*);
    };
}

/// The entry of a format, written like a [`control_entry!`] without `choices`, `list`, `time_of_day` and `check`.
macro_rules! format_entry {
    ($($entry:tt)*) => {
        $crate::presentation::entry::entry_of!(FormatSpec, FormatRules, $($entry)*);
    };
}

/// What [`control_entry!`] and [`format_entry!`] write, for the description trait `$spec` and the rules trait `$rules`.
macro_rules! entry_of {
    (
        $spec:ident, $rules:ident,
        $(#[$doc:meta])*
        $ty:ident: $id:literal, order $order:literal,
        meta: ($label:literal, $description:literal, $icon:literal),
        types: $types:expr,
        rank: |$field_type:pat_param, $has_choices:pat_param| $rank:expr,
        $(choices: $choices:literal,)?
        $(list: $list:literal,)?
        $(links_to: $links_to:literal,)?
        $(time_of_day: $time_of_day:literal,)?
        $(place: $place:ident,)?
        normalize: |$options:pat_param, $field:pat_param| $normalize:expr
        $(, check: $check:expr)?
        $(,)?
    ) => {
        $crate::registry_entry!($(#[$doc])* $ty: $id, order $order);

        impl $crate::presentation::$spec for $ty {
            fn meta(&self) -> $crate::presentation::Meta {
                $crate::presentation::Meta { label: $label, description: $description, icon: $icon }
            }

            fn types(&self) -> &'static [$crate::model::FieldType] {
                $types
            }

            fn default_rank(&self, $field_type: $crate::model::FieldType, $has_choices: bool) -> Option<u8> {
                $rank
            }

            $(fn needs_choices(&self) -> bool {
                $choices
            })?

            $(fn is_list(&self) -> bool {
                $list
            })?

            $(fn links_to(&self) -> Option<&'static str> {
                Some($links_to)
            })?

            $(fn is_time_of_day(&self) -> bool {
                $time_of_day
            })?

            $(fn place(&self) -> $crate::presentation::Place {
                $crate::presentation::Place::$place
            })?

            fn options(&self) -> &'static [$crate::presentation::OptionSpec] {
                OPTIONS
            }
        }

        impl $crate::presentation::$rules for $ty {
            fn normalize(
                &self,
                $options: &::serde_json::Value,
                $field: &$crate::presentation::FieldCtx,
            ) -> Result<::serde_json::Value, String> {
                $normalize
            }

            $(fn check_value(
                &self,
                value: ::serde_json::Value,
                options: &::serde_json::Value,
                field: &$crate::presentation::FieldCtx,
                env: &$crate::presentation::CleanEnv,
            ) -> Result<::serde_json::Value, String> {
                let check: fn(
                    ::serde_json::Value,
                    &::serde_json::Value,
                    &$crate::presentation::FieldCtx,
                    &$crate::presentation::CleanEnv,
                ) -> Result<::serde_json::Value, String> = $check;
                check(value, options, field, env)
            })?
        }
    };
}

pub(crate) use {control_entry, entry_of, format_entry};
