//! Numbers the way a person reads them: digits grouped in the reader's language in the browser and with
//! commas elsewhere, with a fixed number of places or as many as the number has.

use headla_core::items::decimal::Decimal;
use headla_core::presentation::FormatEnv;
use serde_json::{Number, Value};

/// "1234567" as "1,234,567" (the digits of a whole number, without a sign).
pub fn group_thousands(digits: &str) -> String {
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The number as text with `decimals` places (none: as many as it has), digits grouped in the
/// reader's locale in the browser and with commas elsewhere.
pub fn number_text(n: f64, integer: bool, decimals: Option<u32>, env: &FormatEnv) -> String {
    if !n.is_finite() {
        return n.to_string();
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(text) = locale_number(n, integer, decimals, env) {
            return text;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = env;
    let places = decimals.map_or(if integer { 0 } else { 20 }, |d| d as usize);
    let fixed = format!("{:.*}", places.min(20), n.abs());
    let (whole, frac) = fixed.split_once('.').unwrap_or((fixed.as_str(), ""));
    let frac = if decimals.is_none() {
        frac.trim_end_matches('0')
    } else {
        frac
    };
    let sign = if n < 0.0 { "-" } else { "" };
    let grouped = group_thousands(whole);
    if frac.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}.{frac}")
    }
}

/// A decimal (exact text such as `1234.50`) as a person reads it: on `scale` places (none: the places it has, so what was typed is
/// what is shown), digits grouped in the reader's locale in the browser and with commas elsewhere. Text that is not a decimal is
/// shown as it is.
pub fn decimal_text(text: &str, scale: Option<u32>, env: &FormatEnv) -> String {
    let Some(d) = Decimal::parse(text) else {
        return text.to_string();
    };
    let d = scale.map_or(d.clone(), |s| d.with_scale(s));
    let exact = d.text();
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(written) = crate::platform::locale::decimal(&exact, d.scale(), &env.locale) {
            return written;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = env;
    let (sign, digits) = exact
        .strip_prefix('-')
        .map_or(("", exact.as_str()), |rest| ("-", rest));
    let (whole, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let grouped = group_thousands(whole);
    if frac.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}.{frac}")
    }
}

/// The exact digits of a JSON number: written out (`0.000002`) where JSON prints an exponent (`2e-6`), which is no decimal to read or to
/// type (issues #1880, #2003). A number of more digits than a decimal has stays as JSON prints it.
pub fn written_out(n: &Number) -> String {
    Decimal::of_value(&Value::Number(n.clone())).map_or_else(|| n.to_string(), |d| d.text())
}

/// The number of a cell as a person reads it: a whole number, or a decimal (text or number) on the places of the format.
pub fn value_text(v: &Value, integer: bool, decimals: Option<u32>, env: &FormatEnv) -> String {
    match (v, integer) {
        (Value::Number(n), true) => {
            number_text(n.as_f64().unwrap_or(f64::NAN), true, decimals, env)
        }
        (Value::Number(n), false) => decimal_text(&written_out(n), decimals, env),
        (Value::String(s), _) => decimal_text(s, decimals, env),
        (other, _) => other.to_string(),
    }
}

/// An amount of money (a number, or the text of a decimal) with the currency `code` on `places` places: written by the browser in the
/// reader's language ("€1,840.00"), else as the code before the number ("EUR 1,840.00"). None when the value is not a number.
pub fn money_text(v: &Value, code: &str, places: u32, env: &FormatEnv) -> Option<String> {
    let text = match v {
        Value::Number(n) => written_out(n),
        Value::String(s) if Decimal::parse(s.trim()).is_some() => s.trim().to_string(),
        _ => return None,
    };
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(written) = crate::platform::locale::money(&text, code, places, &env.locale) {
            return Some(written);
        }
    }
    Some(format!("{code} {}", decimal_text(&text, Some(places), env)))
}

/// The browser's own way to write the number.
#[cfg(target_arch = "wasm32")]
fn locale_number(n: f64, integer: bool, decimals: Option<u32>, env: &FormatEnv) -> Option<String> {
    let (min, max) = match decimals {
        Some(d) => (d, d),
        None => (0, if integer { 0 } else { 20 }),
    };
    crate::platform::locale::number(n, min, max, &env.locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_grouped_in_threes() {
        let env = FormatEnv::fixed();
        assert_eq!(group_thousands("7"), "7");
        assert_eq!(group_thousands("1234"), "1,234");
        assert_eq!(group_thousands("1234567"), "1,234,567");
        assert_eq!(number_text(1840.0, true, None, &env), "1,840");
        assert_eq!(number_text(-12.5, false, None, &env), "-12.5");
        assert_eq!(number_text(3.0, false, Some(2), &env), "3.00");
        assert_eq!(number_text(1234.5678, false, Some(1), &env), "1,234.6");
    }

    #[test]
    fn a_decimal_is_shown_as_typed_grouped_and_on_the_places_of_the_field() {
        let env = FormatEnv::fixed();
        assert_eq!(decimal_text("19.99", None, &env), "19.99");
        assert_eq!(decimal_text("1234.50", None, &env), "1,234.50");
        assert_eq!(decimal_text("1234.5", Some(2), &env), "1,234.50");
        assert_eq!(decimal_text("-1234567.891", Some(1), &env), "-1,234,567.9");
        assert_eq!(
            decimal_text("0.30000000000000004", None, &env),
            "0.30000000000000004"
        );
        assert_eq!(
            decimal_text("360.99", None, &env),
            "360.99",
            "never 360.98999999999"
        );
        assert_eq!(decimal_text("1000000", None, &env), "1,000,000");
        assert_eq!(decimal_text("abc", None, &env), "abc");
    }

    #[test]
    fn a_cell_value_is_a_number_or_the_text_of_a_decimal() {
        let env = FormatEnv::fixed();
        let words = |v: Value, integer, decimals| value_text(&v, integer, decimals, &env);
        assert_eq!(words(serde_json::json!(1234567), true, None), "1,234,567");
        assert_eq!(words(serde_json::json!("1234.50"), false, None), "1,234.50");
        assert_eq!(words(serde_json::json!(19.99), false, None), "19.99");
        assert_eq!(words(serde_json::json!("13.37"), false, Some(1)), "13.4");
        assert_eq!(words(serde_json::json!(null), false, None), "null");
        // JSON prints these with an exponent (issue #2003).
        assert_eq!(words(serde_json::json!(2e-6), false, None), "0.000002");
        assert_eq!(
            words(serde_json::json!(-2.6e-6), false, Some(6)),
            "-0.000003"
        );
        assert_eq!(
            words(serde_json::json!(1.5e20), false, None),
            "150,000,000,000,000,000,000"
        );
        // A number of more digits than a decimal has is shown as JSON prints it; a text with an exponent is not a decimal.
        assert_eq!(words(serde_json::json!(1e300), false, Some(2)), "1e+300");
        assert_eq!(words(serde_json::json!("2e-6"), false, None), "2e-6");
    }

    #[test]
    fn money_has_its_code_and_exactly_the_places_of_the_format() {
        let env = FormatEnv::fixed();
        let money = |v: Value, places| money_text(&v, "EUR", places, &env);
        assert_eq!(
            money(serde_json::json!(1840), 2),
            Some("EUR 1,840.00".into())
        );
        assert_eq!(
            money(serde_json::json!("19.999"), 2),
            Some("EUR 20.00".into())
        );
        assert_eq!(money(serde_json::json!(-12.5), 0), Some("EUR -13".into()));
        assert_eq!(
            money(serde_json::json!(2e-6), 6),
            Some("EUR 0.000002".into())
        );
        assert_eq!(money(serde_json::json!(2e-6), 2), Some("EUR 0.00".into()));
        assert_eq!(
            money(serde_json::json!(" 7.5 "), 2),
            Some("EUR 7.50".into())
        );
        assert_eq!(money(serde_json::json!("2e-6"), 2), None);
        assert_eq!(money(serde_json::json!("abc"), 2), None);
        assert_eq!(money(serde_json::json!(true), 2), None);
    }
}
