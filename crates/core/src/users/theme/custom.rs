//! A custom theme: a person starts from the light or the dark theme and changes eight colours. Only a fixed list of names and
//! `#rrggbb` values is stored, and the tokens the stylesheet reads are made from them here, so nothing a person types reaches the
//! CSS as text. Every colour pair of the admin is checked against the WCAG 2.2 contrast minimum on the made tokens, and a theme
//! that fails is refused.

use super::colour::{hex, mix, parse_hex, ratio, rgba, Rgb};
use super::tokens::{builtin, failures, Failure, Tokens};
use crate::error::{ApiError, ApiResult};
use crate::items::told;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The colours a person changes: (name, what it colours).
pub const NAMES: [(&str, &str); 8] = [
    ("accent", "Accent: buttons, links, focus"),
    ("background", "Background of the page"),
    ("surface", "Surface of cards and menus"),
    ("text", "Text"),
    ("border", "Border of fields and controls"),
    ("success", "Success"),
    ("warning", "Warning"),
    ("danger", "Danger and errors"),
];

/// The theme a custom one starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Light,
    Dark,
}

/// The base and the eight colours, each `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomTheme {
    pub base: Base,
    pub colours: BTreeMap<String, String>,
}

/// The tokens each colour decides (so a failing pair can say which colours to change).
fn colours_of(token: &str) -> &'static [&'static str] {
    match token {
        "--primary"
        | "--primary-text"
        | "--primary-hover"
        | "--primary-light"
        | "--primary-light-hover"
        | "--on-primary"
        | "--focus" => &["accent"],
        "--page" => &["background"],
        "--surface" => &["surface"],
        "--gray-9" | "--gray-8" | "--gray-7" | "--gray-6" => &["text"],
        "--gray-5" | "--gray-4" | "--gray-3" | "--gray-2" | "--gray-1" | "--gray-0" => &["border"],
        "--green" | "--green-light" => &["success"],
        "--orange" | "--orange-light" => &["warning"],
        "--red" | "--red-light" | "--red-light-hover" | "--red-filled" => &["danger"],
        _ => &[],
    }
}

impl CustomTheme {
    /// The theme as it is before a person changes anything: the colours of the light or the dark theme.
    pub fn from_base(base: Base) -> CustomTheme {
        let colours = match base {
            Base::Light => [
                "#1c4ca8", "#f4f6fa", "#ffffff", "#0b0f17", "#7a869b", "#237a35", "#b34700",
                "#c92a2a",
            ],
            Base::Dark => [
                "#7aaeff", "#030409", "#0e131f", "#e9edf3", "#6b7a96", "#69db7c", "#ff922b",
                "#ff6b6b",
            ],
        };
        let colours = NAMES
            .iter()
            .zip(colours)
            .map(|((n, _), c)| (n.to_string(), c.to_string()))
            .collect();
        CustomTheme { base, colours }
    }

    /// Back to the colours of the base.
    pub fn reset(&self) -> CustomTheme {
        CustomTheme::from_base(self.base)
    }

    fn rgb(&self, name: &str) -> Rgb {
        self.colours
            .get(name)
            .and_then(|c| parse_hex(c))
            .unwrap_or((0.0, 0.0, 0.0))
    }

    /// The tokens of the stylesheet this theme sets (the rest stay those of the base).
    pub fn overrides(&self) -> Tokens {
        let c = |n: &str| self.rgb(n);
        let (accent, text, surface, border) = (c("accent"), c("text"), c("surface"), c("border"));
        let on = if ratio(accent, (255.0, 255.0, 255.0)) >= ratio(accent, (0.0, 0.0, 0.0)) {
            (255.0, 255.0, 255.0)
        } else {
            (0.0, 0.0, 0.0)
        };
        let mut t = Tokens::new();
        let mut put = |name: &str, value: String| {
            t.insert(name.to_string(), value);
        };
        put("--page", hex(c("background")));
        put("--surface", hex(surface));
        for (name, w) in [("--gray-8", 0.92), ("--gray-7", 0.84), ("--gray-6", 0.74)] {
            put(name, hex(mix(text, surface, w)));
        }
        put("--gray-9", hex(text));
        put("--ink-disabled", hex(mix(text, surface, 0.74)));
        put("--gray-5", hex(border));
        for (name, w) in [
            ("--gray-4", 0.45),
            ("--gray-3", 0.3),
            ("--gray-2", 0.2),
            ("--gray-1", 0.12),
            ("--gray-0", 0.06),
        ] {
            put(name, hex(mix(border, surface, w)));
        }
        for name in ["--primary", "--primary-text", "--focus"] {
            put(name, hex(accent));
        }
        put("--on-primary", hex(on));
        put("--on-primary-dim", rgba(on, 0.45));
        put("--primary-hover", hex(mix(accent, on, 0.86)));
        put("--primary-light", rgba(accent, 0.12));
        put("--primary-light-hover", rgba(accent, 0.2));
        for (name, key) in [
            ("green", "success"),
            ("orange", "warning"),
            ("red", "danger"),
        ] {
            put(&format!("--{name}"), hex(c(key)));
            put(&format!("--{name}-light"), rgba(c(key), 0.07));
        }
        put("--red-light-hover", rgba(c("danger"), 0.1));
        put("--red-filled", hex(filled(c("danger"))));
        t
    }

    /// Every token of the theme: the base with the overrides laid over it.
    pub fn tokens(&self) -> Tokens {
        let mut t = builtin(self.base == Base::Dark);
        t.extend(self.overrides());
        t
    }

    /// The pairs that do not reach their minimum, each with the colours of the theme that decide it.
    pub fn failures(&self) -> Vec<(Failure, Vec<&'static str>)> {
        failures(&self.tokens(), false)
            .into_iter()
            .map(|f| {
                let mut who: Vec<&'static str> = [f.foreground.as_str(), f.background.as_str()]
                    .iter()
                    .flat_map(|t| colours_of(t).iter().copied())
                    .collect();
                who.dedup();
                (f, who)
            })
            .collect()
    }

    /// `Ok` when every pair passes; else the problem that says which ones fail.
    pub fn check(&self) -> ApiResult<()> {
        let bad = self.failures();
        if bad.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = bad.iter().take(3).map(|(f, _)| f.message()).collect();
        Err(ApiError::field(
            "custom_theme",
            format!("The colours are too close: {} Change the colours until every pair passes ({} fail).", list.join(" "), bad.len()),
        ))
    }

    /// The custom theme `v` holds (JSON null: none), when it can be read and every pair passes.
    pub fn checked(v: &Value) -> ApiResult<Option<CustomTheme>> {
        if v.is_null() {
            return Ok(None);
        }
        let theme = CustomTheme::parse(v)?;
        theme.check()?;
        Ok(Some(theme))
    }

    /// A theme from JSON (a stored one, a request, an imported file): the base and exactly the eight colours as `#rrggbb`, and nothing
    /// else but an optional `version` 1. Anything else is refused with what is wrong; colours are written in lower case.
    pub fn parse(v: &Value) -> ApiResult<CustomTheme> {
        let bad = |m: &str| ApiError::field("custom_theme", m.to_string());
        let o = v
            .as_object()
            .ok_or_else(|| bad("A custom theme is an object."))?;
        if let Some(extra) = o
            .keys()
            .find(|k| !["version", "base", "colours"].contains(&k.as_str()))
        {
            return Err(bad(&format!("A custom theme has no \"{}\".", told(extra))));
        }
        if o.get("version").is_some_and(|x| x != &json!(1)) {
            return Err(bad(
                "This custom theme has a version this server does not know.",
            ));
        }
        let base = match o.get("base").and_then(Value::as_str) {
            Some("light") => Base::Light,
            Some("dark") => Base::Dark,
            _ => return Err(bad("The base is \"light\" or \"dark\".")),
        };
        let given = o
            .get("colours")
            .and_then(Value::as_object)
            .ok_or_else(|| bad("\"colours\" is an object of colour names."))?;
        if let Some(extra) = given.keys().find(|k| !NAMES.iter().any(|(n, _)| n == k)) {
            return Err(bad(&format!(
                "\"{}\" is not a colour of a custom theme.",
                told(extra)
            )));
        }
        let mut colours = BTreeMap::new();
        for (name, _) in NAMES {
            let value = given
                .get(name)
                .and_then(Value::as_str)
                .ok_or_else(|| bad(&format!("The colour \"{name}\" is missing.")))?;
            let rgb = parse_hex(value)
                .ok_or_else(|| bad(&format!("The colour \"{name}\" is written #rrggbb.")))?;
            colours.insert(name.to_string(), hex(rgb));
        }
        Ok(CustomTheme { base, colours })
    }

    /// The small JSON file a theme is exported as.
    pub fn export(&self) -> Value {
        json!({"version": 1, "base": self.base, "colours": self.colours})
    }
}

/// The danger colour for a button with white text: darkened until white on it reaches 4.5:1.
fn filled(danger: Rgb) -> Rgb {
    let white = (255.0, 255.0, 255.0);
    (0..=20)
        .map(|i| mix((0.0, 0.0, 0.0), danger, f64::from(i) * 0.05))
        .find(|c| ratio(white, *c) >= 4.5)
        .unwrap_or((0.0, 0.0, 0.0))
}

#[cfg(test)]
#[path = "custom_tests.rs"]
mod tests;
