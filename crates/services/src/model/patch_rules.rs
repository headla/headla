//! The formula and form rules of a field change (issue #95).

use super::patch::FieldPatch;
use headla_core::items::rules::{formula_from, rules_from};
use headla_core::{ApiResult, Field};

/// Apply the formula and the rules a change names; what it leaves out stays.
pub(super) fn apply(f: &mut Field, p: &FieldPatch) -> ApiResult<()> {
    if let Some(v) = &p.formula {
        f.formula = formula_from(v)?;
    }
    if let Some(v) = &p.rules {
        f.rules = rules_from(v)?;
    }
    Ok(())
}
