//! The `currency` format (issue #249): a number as an amount of money in the reader's language ("€1,840.00", "1.840,00 €"), with the
//! currency code of ISO 4217 and a number of decimal places.

use crate::presentation::entry::prelude::*;

/// Currency: the code and the places.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CurrencyOptions {
    pub currency: String,
    pub decimals: u32,
}

impl Default for CurrencyOptions {
    fn default() -> Self {
        CurrencyOptions {
            currency: "EUR".into(),
            decimals: 2,
        }
    }
}

/// Is `code` written like a currency code of ISO 4217: three capital letters (ISO 4217 section 6.1, the alphabetic code)?
pub fn is_currency_code(code: &str) -> bool {
    code.len() == 3 && code.chars().all(|c| c.is_ascii_uppercase())
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
    option("currency", "Currency code", OptionKind::Text)
        .hint("EUR")
        .note("Three letters, such as EUR or USD."),
    option("decimals", "Decimal places", OptionKind::Int),
];

crate::presentation::entry::format_entry! {
    /// The `currency` format.
    Currency: "currency", order 65,
    meta: ("Currency", "An amount of money with its currency sign, written the way the reader's language writes it.", "banknote"),
    types: &[T::Integer, T::Float],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<CurrencyOptions>(options, |o| {
        if !is_currency_code(&o.currency) {
            return Err("currency is a code of three capital letters, such as EUR.".into());
        }
        within("decimals", o.decimals, 0, 4)
    }),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_three_capital_letters_and_the_places_are_zero_to_four() {
        let field = FieldCtx {
            field_type: T::Float,
            choices: &[],
        };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"currency": "EUR", "decimals": 2}))
        );
        assert!(ENTRY.normalize(&json!({"currency": "JPY", "decimals": 0}), &field).is_ok());
        for bad in ["eur", "EURO", "E1R", "", "€"] {
            assert!(ENTRY.normalize(&json!({"currency": bad}), &field).is_err(), "{bad}");
        }
        assert!(ENTRY.normalize(&json!({"decimals": 5}), &field).is_err());
        assert!(ENTRY.types().contains(&T::Integer) && !ENTRY.types().contains(&T::String));
        // A short label with the example in its empty box, so the two columns of the editor stay level (issue #249).
        // The option is not called by the name of its format, and says under the box what a code looks like.
        assert_eq!((OPTIONS[0].label, OPTIONS[0].hint), ("Currency code", "EUR"));
        assert!(OPTIONS[0].note.contains("EUR or USD"));
        assert_eq!(OPTIONS[1].hint, "", "no example where none is needed");
    }
}
