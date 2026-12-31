//! The `link` format: a link.

use crate::presentation::entry::prelude::*;

/// The prefixes a link may have: none (the value is the whole address), or a scheme that cannot run
/// script (never `javascript:` or `data:`).
pub const LINK_PREFIXES: [&str; 5] = ["", "https://", "http://", "mailto:", "tel:"];

/// Link: a prefix that makes the value an address, and whether it opens in a new tab.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct LinkOptions {
    pub prefix: String,
    pub new_tab: bool,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("prefix", "Written before the value", OptionKind::Pick(&LINK_PREFIXES)),
        option("new_tab", "Opens in a new tab", OptionKind::Bool(false)),
    ];

crate::presentation::entry::format_entry! {
    /// The `link` format.
    Link: "link", order 70,
    meta: ("Link", "A link, when the value is an address that cannot run script.", "external-link"),
    types: &[T::String, T::Text],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<LinkOptions>(options, |o| {
        if LINK_PREFIXES.contains(&o.prefix.as_str()) {
            Ok(())
        } else {
            Err(format!(
                "prefix is one of: {}.",
                LINK_PREFIXES.map(|p| format!("\"{p}\"")).join(", ")
            ))
        }
    }),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_has_no_prefix_that_can_run_script() {
        let field = FieldCtx { field_type: T::String, choices: &[] };
        for prefix in ["", "https://", "mailto:", "tel:", "http://"] {
            assert!(ENTRY.normalize(&json!({"prefix": prefix}), &field).is_ok(), "{prefix}");
        }
        for prefix in ["javascript:", "data:", "file://", "HTTPS://"] {
            assert!(ENTRY.normalize(&json!({"prefix": prefix}), &field).is_err(), "{prefix}");
        }
    }
}
