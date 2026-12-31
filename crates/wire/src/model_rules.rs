//! The form rule of a field as the API shows and takes it (issue #95).

use serde::Serialize;

/// One form rule of a field: when `when` holds, the action does its work (issue #95).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RuleShape {
    /// `show`, `required`, `readonly`, `set` or `valid`.
    pub action: String,
    /// The condition, an expression over the fields of the item.
    pub when: String,
    /// `valid`: what to say when the condition does not hold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// `set`: the expression that gives the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

crate::json_read!(RuleShape {
    action,
    when,
    message: default,
    value: default
});
