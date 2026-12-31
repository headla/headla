//! Colours as numbers: reading `#rrggbb` (strictly) and the forms the token files use, mixing, and the WCAG 2.2 contrast ratio
//! (SC 1.4.3 and SC 1.4.11). Pure, so the server checks a custom theme with the same code the admin shows it with.

/// An opaque colour, each channel 0 to 255.
pub type Rgb = (f64, f64, f64);

/// `#rrggbb` and nothing else: seven characters, hex digits (what a person may store in a custom theme).
pub fn parse_hex(value: &str) -> Option<Rgb> {
    let h = value.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(f64::from);
    Some((n(0)?, n(2)?, n(4)?))
}

/// `#rgb`, `#rrggbb`, `#fff`, `white` or `rgba(r, g, b, a)` as written in the token files: (colour, alpha).
pub fn parse_css(value: &str) -> Option<(Rgb, f64)> {
    let v = value.trim();
    if v == "white" {
        return Some(((255.0, 255.0, 255.0), 1.0));
    }
    if let Some(h) = v.strip_prefix('#') {
        let full: String = if h.len() == 3 {
            h.chars().flat_map(|c| [c, c]).collect()
        } else {
            h.to_string()
        };
        return parse_hex(&format!("#{full}")).map(|c| (c, 1.0));
    }
    let inner = v.strip_prefix("rgba(")?.strip_suffix(')')?;
    let p: Vec<f64> = inner
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    (p.len() == 4).then(|| ((p[0], p[1], p[2]), p[3]))
}

/// `top` (with its alpha) laid over `under`.
pub fn blend(top: (Rgb, f64), under: Rgb) -> Rgb {
    let (c, a) = top;
    mix(c, under, a)
}

/// `weight` of `a` and the rest of `b`.
pub fn mix(a: Rgb, b: Rgb, weight: f64) -> Rgb {
    (
        a.0 * weight + b.0 * (1.0 - weight),
        a.1 * weight + b.1 * (1.0 - weight),
        a.2 * weight + b.2 * (1.0 - weight),
    )
}

fn linear(c: f64) -> f64 {
    let c = c / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance.
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * linear(c.0) + 0.7152 * linear(c.1) + 0.0722 * linear(c.2)
}

/// WCAG contrast ratio of two opaque colours.
pub fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The hue of a colour in degrees (0 to 360) from the strongest channel, on any scale of the channels; 0 for a grey.
pub fn hue((r, g, b): Rgb) -> f64 {
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    if d == 0.0 {
        return 0.0;
    }
    let sector = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    sector * 60.0
}

/// `#rrggbb` of a colour (channels rounded and kept in range).
pub fn hex(c: Rgb) -> String {
    let n = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", n(c.0), n(c.1), n(c.2))
}

/// `rgba(r, g, b, a)` of a colour and an alpha.
pub fn rgba(c: Rgb, alpha: f64) -> String {
    let n = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    format!("rgba({}, {}, {}, {alpha})", n(c.0), n(c.1), n(c.2))
}

/// Is this the name of a custom property of the stylesheet (`--primary`: lower case letters, digits and dashes)?
pub fn is_token_name(name: &str) -> bool {
    let rest = name.strip_prefix("--").unwrap_or("");
    !rest.is_empty()
        && rest.len() <= 40
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Is this a colour the page may be given as the value of a custom property: lower case `#rrggbb` or `rgba(r, g, b, a)` as
/// `rgba()` above writes it, and nothing else?
pub fn is_token_value(value: &str) -> bool {
    if let Some(h) = value.strip_prefix('#') {
        return h.len() == 6 && h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    }
    let Some(inner) = value
        .strip_prefix("rgba(")
        .and_then(|v| v.strip_suffix(')'))
    else {
        return false;
    };
    let parts: Vec<&str> = inner.split(", ").collect();
    parts.len() == 4
        && parts[..3]
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
        && !parts[3].is_empty()
        && parts[3].len() <= 5
        && parts[3].chars().all(|c| c.is_ascii_digit() || c == '.')
}

#[cfg(test)]
#[path = "colour_tests.rs"]
mod tests;
