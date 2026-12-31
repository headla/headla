//! Reading and writing colours as people type them: `#0e9f8e`, `#0fa`, `0e9f8e` or
//! `rgb(14, 159, 142)`. The value is always lower-case `#rrggbb`. Pure code, unit-tested.

/// Red, green and blue, 0 to 255.
pub type Rgb = (u8, u8, u8);

/// Read a typed colour: three or six hex digits with or without `#`, `rgb(r, g, b)` (also with
/// spaces instead of commas), or a CSS colour name (`tomato`).
pub fn parse_color(text: &str) -> Option<Rgb> {
    let t = text.trim().to_lowercase();
    if let Some(inner) = t.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split([',', ' ']).filter(|p| !p.is_empty()).collect();
        if parts.len() != 3 {
            return None;
        }
        let n = |p: &str| p.parse::<u16>().ok().filter(|v| *v <= 255).map(|v| v as u8);
        return Some((n(parts[0])?, n(parts[1])?, n(parts[2])?));
    }
    if let Some(rgb) = super::names::named(&t) {
        return Some(rgb);
    }
    let hex = t.strip_prefix('#').unwrap_or(&t);
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let pair = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    match hex.len() {
        6 => Some((pair(0)?, pair(2)?, pair(4)?)),
        3 => {
            let d = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
            Some((d(0)?, d(1)?, d(2)?))
        }
        _ => None,
    }
}

/// `#rrggbb`.
pub fn to_hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `rgb(14, 159, 142)`.
pub fn to_rgb_text((r, g, b): Rgb) -> String {
    format!("rgb({r}, {g}, {b})")
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
