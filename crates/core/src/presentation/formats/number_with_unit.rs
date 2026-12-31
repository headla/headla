//! The `number-with-unit` format: a number with a unit: "12.5 kg", "€ 40".

use crate::presentation::entry::prelude::*;

/// The longest unit, in characters.
pub const MAX_UNIT_LEN: usize = 16;

const POSITIONS: &[&str] = &["after", "before"];

/// Where the unit stands.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    #[default]
    After,
    Before,
}

/// Number with unit.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UnitOptions {
    pub unit: String,
    pub position: Position,
    pub decimals: Option<u32>,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("unit", "Unit", OptionKind::Text),
        option("position", "Unit stands", OptionKind::Pick(POSITIONS)),
        option("decimals", "Decimal places", OptionKind::Int),
    ];

crate::presentation::entry::format_entry! {
    /// The `number-with-unit` format.
    NumberWithUnit: "number-with-unit", order 60,
    meta: ("Number with unit", "A number with a unit, before or after it, with a number of decimal places.", "ruler"),
    types: &[T::Integer, T::Float],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<UnitOptions>(options, |o| {
        short("unit", &o.unit, MAX_UNIT_LEN)?;
        if o.decimals.is_some_and(|d| d > 10) {
            return Err("decimals is between 0 and 10.".into());
        }
        Ok(())
    }),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_stored_complete_and_checked() {
        let field = FieldCtx { field_type: T::Float, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&json!({"unit": "kg"}), &field),
            Ok(json!({"unit": "kg", "position": "after", "decimals": null}))
        );
        assert!(ENTRY.normalize(&json!({"decimals": 11}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"unit": "x".repeat(17)}), &field).is_err());
    }
}
