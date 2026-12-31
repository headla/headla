//! The colour tokens of the admin checked against WCAG 2.2 AA (SC 1.4.3 Contrast Minimum: 4.5:1
//! for text; SC 1.4.11 Non-text Contrast: 3:1 for the borders, icons and focus rings that
//! identify a control). The tokens are read from the token files of the stylesheet, `styles/tokens/light.css`
//! and `styles/tokens/dark.css` (laid over the light ones), so a change of a colour that breaks a pair breaks
//! this test. The pure functions are used by the test only.
//!
//! The colour maths and the pair check are the ones of `headla-core` (`users::theme`), where the server checks a custom theme
//! with them; this file adds only what the admin's own test looks for (no teal left in the token files).

use headla_core::users::theme::colour::hue;
pub use headla_core::users::theme::colour::{parse_css as parse, ratio, Rgb};
pub use headla_core::users::theme::tokens::Tokens;
use headla_core::users::theme::tokens::{builtin, failures as check, unresolved, Failure};

/// Light tokens, and the dark theme's tokens laid over them.
fn themes() -> (Tokens, Tokens) {
    (builtin(false), builtin(true))
}

/// Check every pair of one theme, the 7:1 ones included; the failures, one line each.
fn failures(t: &Tokens, _dark: bool) -> Vec<String> {
    check(t, true).iter().map(Failure::message).collect()
}

/// The hue of a colour in degrees (0 to 360), and its saturation (0 to 1).
fn hue_and_saturation(c: Rgb) -> (f64, f64) {
    let (r, g, b) = (c.0 / 255.0, c.1 / 255.0, c.2 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0);
    }
    let l = (max + min) / 2.0;
    (hue((r, g, b)), d / (1.0 - (2.0 * l - 1.0).abs()))
}

/// The tokens of a theme whose colour is teal: a hue from green-cyan to cyan (150° to 200°) that is not grey.
fn teal_tokens(t: &Tokens) -> Vec<String> {
    let mut bad: Vec<String> = t
        .iter()
        .filter_map(|(name, value)| {
            let (c, _) = parse(value)?;
            let (h, s) = hue_and_saturation(c);
            (s > 0.25 && (150.0..=200.0).contains(&h)).then(|| format!("{name}: {value}"))
        })
        .collect();
    bad.sort();
    bad
}

#[cfg(test)]
#[path = "contrast_tests.rs"]
mod tests;
