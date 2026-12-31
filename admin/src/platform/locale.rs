//! The language of the browser and what it writes in that language: a date and time, the name of a month
//! or a weekday, a number. Outside the browser (unit tests) there is no locale: only `language` exists
//! there (it gives the default), and the callers write the English form.

/// The language and region of the browser (`default` when it can't be read).
pub fn language(default: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.navigator().language())
            .unwrap_or_else(|| default.into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        default.to_string()
    }
}

/// The instant `iso` written with the browser's locale format in the time zone `zone` (a zone the browser knows), with 24-hour clock
/// and the given `fields` (`("day", "numeric")`, `("month", "short")` ...). None when it is not a date.
#[cfg(target_arch = "wasm32")]
pub fn date_time(iso: &str, fields: &[(&str, &str)], lang: &str, zone: &str) -> Option<String> {
    use wasm_bindgen::JsValue;
    let date = js_sys::Date::new(&JsValue::from_str(iso));
    if date.get_time().is_nan() {
        return None;
    }
    let options = js_sys::Object::new();
    for (key, value) in fields {
        js_sys::Reflect::set(&options, &(*key).into(), &(*value).into()).ok()?;
    }
    js_sys::Reflect::set(&options, &"hour12".into(), &JsValue::FALSE).ok()?;
    js_sys::Reflect::set(&options, &"timeZone".into(), &zone.into()).ok()?;
    date.to_locale_string(lang, &options).as_string()
}

/// One part (`month` long, or a `weekday` of the given style) of the day `y`-`m`-`d` in the locale.
#[cfg(target_arch = "wasm32")]
pub fn day_part(locale: &str, (y, m, d): (u32, u32, u32), key: &str, style: &str) -> String {
    use wasm_bindgen::JsValue;
    let date = js_sys::Date::new_with_year_month_day(y, m as i32 - 1, d as i32);
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &key.into(), &JsValue::from_str(style));
    date.to_locale_string(locale, &options)
        .as_string()
        .unwrap_or_default()
}

/// The number written with the locale and between `min` and `max` decimal places; None when the
/// browser cannot.
#[cfg(target_arch = "wasm32")]
pub fn number(n: f64, min: u32, max: u32, lang: &str) -> Option<String> {
    use wasm_bindgen::{JsCast, JsValue};
    let options = js_sys::Object::new();
    for (key, value) in [
        ("minimumFractionDigits", min),
        ("maximumFractionDigits", max),
    ] {
        js_sys::Reflect::set(&options, &key.into(), &JsValue::from_f64(f64::from(value))).ok()?;
    }
    let number = JsValue::from_f64(n);
    let method = js_sys::Reflect::get(&number, &"toLocaleString".into()).ok()?;
    let method: js_sys::Function = method.dyn_into().ok()?;
    method
        .call2(&number, &lang.into(), &options)
        .ok()?
        .as_string()
}

/// A decimal (exact text such as `1234.50`) written with the locale on exactly `scale` places. The browser reads the text itself (a
/// number format takes an exact decimal), so no float stands in between; None when the browser cannot (more places than it knows).
#[cfg(target_arch = "wasm32")]
pub fn decimal(text: &str, scale: u32, lang: &str) -> Option<String> {
    if scale > 20 {
        return None;
    }
    exact(text, scale, lang, js_sys::Object::new())
}

/// Exact decimal text written by the browser's number format of `lang` with `options` and exactly `scale` places.
#[cfg(target_arch = "wasm32")]
fn exact(text: &str, scale: u32, lang: &str, options: js_sys::Object) -> Option<String> {
    use wasm_bindgen::JsValue;
    for key in ["minimumFractionDigits", "maximumFractionDigits"] {
        js_sys::Reflect::set(&options, &key.into(), &JsValue::from_f64(f64::from(scale))).ok()?;
    }
    let locales = js_sys::Array::of1(&JsValue::from_str(lang));
    let format = js_sys::Intl::NumberFormat::new(&locales, &options).format();
    format
        .call1(&JsValue::UNDEFINED, &JsValue::from_str(text))
        .ok()?
        .as_string()
}

/// An amount (exact text such as `1840.5`) written as money with the locale: the sign of the currency `code` (ISO 4217) and exactly
/// `scale` places ("€1,840.50", "1.840,50 €"). None when the browser cannot (a code it does not know, more places than it allows).
#[cfg(target_arch = "wasm32")]
pub fn money(text: &str, code: &str, scale: u32, lang: &str) -> Option<String> {
    use wasm_bindgen::JsValue;
    // A code that is not three capital letters makes the browser throw: it is never handed over.
    if scale > 20 || !headla_core::presentation::formats::currency::is_currency_code(code) {
        return None;
    }
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"style".into(), &"currency".into()).ok()?;
    js_sys::Reflect::set(&options, &"currency".into(), &JsValue::from_str(code)).ok()?;
    exact(text, scale, lang, options)
}
