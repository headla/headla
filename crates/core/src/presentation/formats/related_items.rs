//! The `related-items` format: the titles of the related items of a one-to-many or many-to-many, the first few and a count.

use crate::presentation::entry::prelude::*;

/// Related items: how many titles are shown before "+ n more".
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ItemsOptions {
    pub shown: u32,
}

impl Default for ItemsOptions {
    fn default() -> Self {
        ItemsOptions { shown: 3 }
    }
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("shown", "Titles shown", OptionKind::Int),
    ];

crate::presentation::entry::format_entry! {
    /// The `related-items` format.
    RelatedItems: "related-items", order 90,
    meta: ("Related items", "The titles of the related items, the first few and how many more.", "list"),
    types: &[T::O2m, T::M2m],
    rank: |field_type, _| matches!(field_type, T::O2m | T::M2m).then_some(1),
    normalize: |options, _| normal_with::<ItemsOptions>(options, |o| within("shown", o.shown, 1, 20)),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_titles_are_shown_by_default_and_at_most_twenty() {
        let field = FieldCtx { field_type: T::M2m, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"shown": 3})));
        assert!(ENTRY.normalize(&json!({"shown": 21}), &field).unwrap_err().contains("shown"));
    }
}
