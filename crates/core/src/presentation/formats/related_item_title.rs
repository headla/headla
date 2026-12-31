//! The `related-item-title` format: the title of the related item.

use crate::presentation::entry::prelude::*;

/// Related item title: also the id.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct TitleOptions {
    pub show_id: bool,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("show_id", "Show the id in the tooltip", OptionKind::Bool(false)),
    ];

crate::presentation::entry::format_entry! {
    /// The `related-item-title` format.
    RelatedItemTitle: "related-item-title", order 80,
    meta: ("Related item title", "The title of the related item, and its id in the tooltip if you like.", "link-2"),
    types: &[T::M2o, T::O2o, T::O2oInverse],
    rank: |field_type, _| matches!(field_type, T::M2o | T::O2o | T::O2oInverse).then_some(1),
    normalize: |options, _| normal_with::<TitleOptions>(options, |_| Ok(())),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_the_id_is_off_by_default() {
        let field = FieldCtx { field_type: T::M2o, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"show_id": false})));
    }
}
