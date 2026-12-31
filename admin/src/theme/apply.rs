//! Putting the person's theme on the page: the word they chose becomes the attributes the stylesheet selects on, and a custom theme
//! its custom properties (made by `headla-core` from eight validated colours). The choice is also kept in local storage for the
//! next first paint (`assets/theme-init.js` reads it before the stylesheet).

use crate::platform::theme;
use headla_core::users::theme::{Base, Choice, CustomTheme, Preferences};
use serde_json::{json, Value};

/// The preferences the server holds for a person (a word and the custom theme); ones that are not readable follow the system.
pub fn from_wire(p: &headla_wire::users::Preferences) -> Preferences {
    Preferences::parse(&Value::String(p.theme.clone()), &p.custom_theme).unwrap_or_default()
}

fn base_word(base: Base) -> &'static str {
    match base {
        Base::Light => "light",
        Base::Dark => "dark",
    }
}

/// The custom properties of a custom theme, as (name, value).
fn vars(custom: &CustomTheme) -> Vec<(String, String)> {
    custom.overrides().into_iter().collect()
}

/// The attributes and properties for a choice: (word of the choice, theme the stylesheet selects, custom properties).
fn parts(p: &Preferences) -> (&'static str, &'static str, Vec<(String, String)>) {
    match (p.choice, &p.custom) {
        (Choice::Custom, Some(c)) => ("custom", base_word(c.base), vars(c)),
        (Choice::Light, _) => ("light", "light", vec![]),
        (Choice::Dark, _) => ("dark", "dark", vec![]),
        _ => ("system", "system", vec![]),
    }
}

/// The copy for the next first paint, as the text `theme-init.js` reads.
pub fn copy_of(p: &Preferences) -> String {
    let (choice, theme, vars) = parts(p);
    json!({ "choice": choice, "base": theme, "vars": vars }).to_string()
}

/// Show the preferences on the page and keep the copy for the next first paint.
pub fn apply(p: &Preferences) {
    let (choice, theme_word, vars) = parts(p);
    theme::apply(choice, theme_word, &vars);
    theme::remember(&copy_of(p));
}

/// Show a custom theme on the page while it is edited: nothing is kept until it is saved.
pub fn preview(custom: &CustomTheme) {
    theme::apply("custom", base_word(custom.base), &vars(custom));
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
