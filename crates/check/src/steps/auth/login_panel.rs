//! The verdict on the default sign-in panel (issue #32): it may draw its 10 stars, its 2 navy layers and the one logo, and
//! nothing else, so the "H" tile and the three short lines of the #18 artwork, or any mark drawn another way, fail the
//! login step. Plain data in, a fault out, so unit tests can hold it.

/// What the panel is made of, read in the page: the background layers, the children, the text, the content of every
/// `::before` and `::after` (picture panel, art, logo), the logo's own layers, and the shadows and borders of all three.
#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct Panel {
    layers: String,
    children: u32,
    text: u32,
    pseudo: Vec<String>,
    logo_children: u32,
    logo_layers: String,
    shadows: Vec<String>,
    borders: Vec<String>,
    pub(crate) dark: bool,
}

/// What draws a mark beyond the stars, the two navy layers and the one logo, or `None` when nothing does.
pub(crate) fn marks_fault(p: &Panel) -> Option<String> {
    let layers = layers(&p.layers);
    let stars = layers.iter().filter(|l| is_star(l)).count();
    let navy = layers.iter().filter(|l| is_navy(l)).count();
    let logo = layers_of_logo(&p.logo_layers);
    if let Some(other) = layers.iter().find(|l| !is_star(l) && !is_navy(l)) {
        Some(format!("a background layer that is not a star: {other}"))
    } else if (stars, navy) != (10, 2) {
        Some(format!("{stars} stars and {navy} navy layers, not 10 and 2"))
    } else if p.children != 1 || p.logo_children != 0 || p.text != 0 {
        Some(format!("{} children, {} inside the logo and {} letters", p.children, p.logo_children, p.text))
    } else if let Some(c) = p.pseudo.iter().find(|c| *c != "none") {
        Some(format!("a ::before or ::after with content {c}"))
    } else if let Some(s) = p.shadows.iter().find(|s| *s != "none") {
        Some(format!("a box-shadow {s}"))
    } else if let Some(b) = p.borders.iter().find(|b| *b != "0px") {
        Some(format!("a border {b} wide"))
    } else {
        logo
    }
}

/// The logo is one layer: the mark file.
fn layers_of_logo(raw: &str) -> Option<String> {
    let layers = layers(raw);
    match layers.as_slice() {
        [one] if one.starts_with("url(") && one.contains("headla-mark-colour-on-dark.svg") => None,
        _ => Some(format!("a logo of the layers {raw}")),
    }
}

/// The layers of a computed `background-image`, split at the commas outside brackets.
fn layers(raw: &str) -> Vec<&str> {
    let (mut depth, mut start, mut out) = (0i32, 0usize, Vec::new());
    for (i, c) in raw.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(raw[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(raw[start..].trim());
    out.retain(|l| !l.is_empty() && *l != "none");
    out
}

/// What a radial gradient says before its first colour: its size and where it sits.
fn prelude(layer: &str) -> Option<&str> {
    let inner = layer.strip_prefix("radial-gradient(")?;
    inner.split_once(", ").map(|(head, _)| head)
}

/// A star: a dot of at most 2 by 2 px.
fn is_star(layer: &str) -> bool {
    let Some((size, _)) = prelude(layer).and_then(|p| p.split_once(" at ")) else {
        return false;
    };
    let px: Vec<Option<f64>> = size
        .split(' ')
        .map(|v| v.strip_suffix("px").and_then(|n| n.parse().ok()))
        .collect();
    px.len() == 2 && px.iter().all(|v| v.is_some_and(|n| n > 0.0 && n <= 2.0))
}

/// A navy layer: an ellipse at least half the panel wide (or the default size), centred across.
fn is_navy(layer: &str) -> bool {
    let Some(p) = prelude(layer) else {
        return false;
    };
    let (size, at) = p.split_once("at ").unwrap_or(("", p));
    let size = size.trim().trim_start_matches("ellipse").trim();
    let wide = size.is_empty()
        || size
            .split(' ')
            .all(|v| v.strip_suffix('%').and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| n >= 40.0));
    wide && at.starts_with("50% ")
}

/// Does the text of a page for someone signed out name the version of the admin (issue #1374)?
pub(super) fn names_the_version(text: &str) -> bool {
    text.contains(admin_version())
}

/// The admin's version, the one of its build: read from the admin's own manifest, since this
/// crate is built apart from the admin and has a version of its own.
pub(super) fn admin_version() -> &'static str {
    version_of(include_str!("../../../../../admin/Cargo.toml"))
}

/// The `version = "…"` of a manifest's `[package]` table, or "" when it has none.
fn version_of(manifest: &str) -> &str {
    let mut in_package = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if let Some(v) = line.strip_prefix("version = \"").filter(|_| in_package) {
            return v.strip_suffix('"').unwrap_or("");
        }
    }
    ""
}

#[cfg(test)]
#[path = "login_panel_tests.rs"]
mod tests;
