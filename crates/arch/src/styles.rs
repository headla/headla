//! Style rules: a colour is written in one place, the token files `admin/styles/tokens/light.css` and
//! `dark.css`; every other style file, and the Rust of the admin, uses a token (`var(--name)`). Every
//! style file is listed in `admin/styles/order.txt` (by name or by a `<folder>/*` line; the order is the cascade), and the joined stylesheet is
//! built from that list.

pub use crate::comments::{without_css_comments, without_rust_comments};

/// True when `text` holds a colour written as `#rgb`, `#rrggbb` (also with an alpha part), `%23rrggbb` (a
/// colour inside a data address) or `rgb(`, `rgba(`, `hsl(`, `hsla(`.
pub fn has_colour(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if ["rgb(", "rgba(", "hsl(", "hsla("]
        .iter()
        .any(|f| lower.contains(f))
    {
        return true;
    }
    hex_at(&lower, "#") || hex_at(&lower, "%23")
}

/// Is there a hexadecimal colour (3, 4, 6 or 8 digits, not part of a longer word) after `marker`?
fn hex_at(text: &str, marker: &str) -> bool {
    text.match_indices(marker).any(|(at, _)| {
        let digits: String = text[at + marker.len()..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        let after = text[at + marker.len() + digits.len()..].chars().next();
        let ends = after.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        matches!(digits.len(), 3 | 4 | 6 | 8) && ends
    })
}

/// The style files (path, text) outside the token files that write a colour. A colour inside a comment does not count:
/// an issue number such as `#250` in a comment is not a colour.
pub fn colours_outside_the_tokens(styles: &[(String, String)]) -> Vec<String> {
    styles
        .iter()
        .filter(|(path, _)| !path.starts_with("admin/styles/tokens/"))
        .filter(|(_, text)| without_css_comments(text).lines().any(has_colour))
        .map(|(path, _)| path.clone())
        .collect()
}

/// The files of the admin whose colours are not styling: the colour picker, its presets and the palette of the
/// collection icons are colours people choose (stored as `#rrggbb`), and the gallery and the sample of a colour
/// control show one. Every colour that styles the admin is a token.
pub const COLOUR_CHOICES: &[&str] = &[
    "admin/src/components/icons/lucide/colors.rs",
    "admin/src/components/icons/lucide/picker.rs",
    "admin/src/components/inputs/color_input/",
    "admin/src/features/gallery/text.rs",
    "admin/src/presentation/controls/color.rs",
];

/// The Rust files of the admin (not their tests, not [`COLOUR_CHOICES`]) that write a colour in code: not in a comment
/// of any form (`//`, `/* */`), while a string that holds `//` or `/*` is still code.
pub fn colours_in_admin_code(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(path, _)| path.starts_with("admin/src/"))
        .filter(|(path, _)| !path.contains("_tests") && !path.ends_with("/contrast.rs"))
        .filter(|(path, _)| !COLOUR_CHOICES.iter().any(|c| path.starts_with(c)))
        .filter(|(_, text)| {
            // Comments of every form go first (an issue number is not a colour, issue #426); the tests of a file are at
            // its end (`#[cfg(test)]`): they may use any colour.
            let code = without_rust_comments(text);
            let code = code.split("#[cfg(test)]").next().unwrap_or(&code);
            code.lines().any(has_colour)
        })
        .map(|(path, _)| path.clone())
        .collect()
}
