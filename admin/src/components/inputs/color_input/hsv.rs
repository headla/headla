//! The maths of the colour picker: a colour as hue (0 to 360), saturation and brightness (0 to 100), what the
//! place of a pointer in the area or on the hue strip gives, what the keys do, and the list of recently used
//! colours. Pure code, unit-tested.

use super::parse::Rgb;
use headla_core::users::theme::colour::hue as hue_of;

/// Hue in degrees (0 to 360), saturation and brightness in percent (0 to 100).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Hsv {
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

/// How many recently used colours are kept.
pub const RECENT: usize = 8;

/// A colour as hue, saturation and brightness; a grey or black (which has no hue) keeps `hue`.
pub fn from_rgb((r, g, b): Rgb, hue: f64) -> Hsv {
    let (r, g, b) = (f64::from(r), f64::from(g), f64::from(b));
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let v = max / 255.0 * 100.0;
    if d == 0.0 || max == 0.0 {
        return Hsv { h: hue, s: 0.0, v };
    }
    Hsv {
        h: hue_of((r, g, b)),
        s: d / max * 100.0,
        v,
    }
}

/// The colour of a hue, saturation and brightness.
pub fn to_rgb(c: Hsv) -> Rgb {
    let v = c.v.clamp(0.0, 100.0) / 100.0 * 255.0;
    let s = c.s.clamp(0.0, 100.0) / 100.0;
    let h = c.h.rem_euclid(360.0) / 60.0;
    let f = h - h.floor();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match h.floor() as u8 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    let byte = |x: f64| x.round().clamp(0.0, 255.0) as u8;
    (byte(r), byte(g), byte(b))
}

/// The colour at a place in the area: `x` across (saturation) and `y` down (less brightness), each 0 to 1.
pub fn in_area(c: Hsv, x: f64, y: f64) -> Hsv {
    Hsv {
        s: x.clamp(0.0, 1.0) * 100.0,
        v: (1.0 - y.clamp(0.0, 1.0)) * 100.0,
        ..c
    }
}

/// The colour at a place on the hue strip, 0 to 1 across.
pub fn on_hue(c: Hsv, x: f64) -> Hsv {
    Hsv {
        h: x.clamp(0.0, 1.0) * 360.0,
        ..c
    }
}

/// What a key does in the area: Left and Right change the saturation, Up and Down the brightness (one step, ten
/// with Shift), Page Up and Page Down the brightness by ten, Home and End the saturation to its ends.
pub fn area_key(c: Hsv, key: &str, shift: bool) -> Option<Hsv> {
    let by = if shift { 10.0 } else { 1.0 };
    let pct = |x: f64| x.clamp(0.0, 100.0);
    Some(match key {
        "ArrowRight" => Hsv {
            s: pct(c.s + by),
            ..c
        },
        "ArrowLeft" => Hsv {
            s: pct(c.s - by),
            ..c
        },
        "ArrowUp" => Hsv {
            v: pct(c.v + by),
            ..c
        },
        "ArrowDown" => Hsv {
            v: pct(c.v - by),
            ..c
        },
        "PageUp" => Hsv {
            v: pct(c.v + 10.0),
            ..c
        },
        "PageDown" => Hsv {
            v: pct(c.v - 10.0),
            ..c
        },
        "Home" => Hsv { s: 0.0, ..c },
        "End" => Hsv { s: 100.0, ..c },
        _ => return None,
    })
}

/// What a key does on the hue strip (WAI-ARIA Authoring Practices "Slider"): Right and Up one degree more, Left and
/// Down one less (ten with Shift), Page Up and Page Down ten, Home and End the ends.
pub fn hue_key(c: Hsv, key: &str, shift: bool) -> Option<Hsv> {
    let by = if shift { 10.0 } else { 1.0 };
    let h = match key {
        "ArrowRight" => c.h + by,
        "ArrowUp" => c.h + by,
        "ArrowLeft" => c.h - by,
        "ArrowDown" => c.h - by,
        "PageUp" => c.h + 10.0,
        "PageDown" => c.h - 10.0,
        "Home" => 0.0,
        "End" => 360.0,
        _ => return None,
    };
    Some(Hsv {
        h: h.clamp(0.0, 360.0),
        ..c
    })
}

/// Where the picker stands for `value`: its own place `held` while that still gives the value (so a grey keeps its
/// hue), else the value read afresh, keeping the hue; `held` when the value is not a colour.
pub fn shown(value: &str, held: Hsv) -> Hsv {
    match super::parse_color(value) {
        Some(rgb) if to_rgb(held) == rgb => held,
        Some(rgb) => from_rgb(rgb, held.h),
        None => held,
    }
}

/// Is `text` a colour written `#rrggbb`?
fn is_hex(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// The recently used colours with `hex` first (once, lower-case), at most [`RECENT`]; text that is not `#rrggbb`
/// leaves the list as it is.
pub fn remember(list: &[String], hex: &str) -> Vec<String> {
    let hex = hex.trim().to_ascii_lowercase();
    if !is_hex(&hex) {
        return list.to_vec();
    }
    let rest = list.iter().filter(|c| **c != hex).cloned();
    std::iter::once(hex.clone())
        .chain(rest)
        .take(RECENT)
        .collect()
}

/// The stored text of the recently used colours after a pick of `hex`, from the list `stored` as it stands now (read it
/// fresh at each pick, so another control's colour is kept). `replacing` is the colour the same drag put in front a
/// moment ago: it is dropped, so a drag leaves one colour. `None` when `hex` is not `#rrggbb`.
pub fn recent_after_pick(stored: &str, replacing: Option<&str>, hex: &str) -> Option<String> {
    if !is_hex(&hex.trim().to_ascii_lowercase()) {
        return None;
    }
    let mut list = read_recent(stored);
    if let Some(old) = replacing.map(str::to_ascii_lowercase) {
        list.retain(|c| *c != old);
    }
    Some(remember(&list, hex).join(","))
}

/// One step of a gesture: the stored text after `hex`, and the colour this step added that the next step of the same
/// gesture may replace (`None` when `hex` was in the list before, so the gesture never removes an older entry).
pub fn pick_step(
    stored: &str,
    replacing: Option<&str>,
    hex: &str,
) -> Option<(String, Option<String>)> {
    let next = recent_after_pick(stored, replacing, hex)?;
    let lower = hex.trim().to_ascii_lowercase();
    let known = read_recent(stored).contains(&lower)
        && replacing.map(str::to_ascii_lowercase).as_deref() != Some(&lower);
    Some((next, (!known).then_some(lower)))
}

/// What a screen reader says for the area: the saturation and the brightness in whole percent (both change with the keys).
pub fn area_spoken(c: Hsv) -> (i32, i32) {
    (c.s.round() as i32, c.v.round() as i32)
}

/// The recently used colours as they are kept (separated by commas), without what is not `#rrggbb`.
pub fn read_recent(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|c| is_hex(c))
        .map(str::to_ascii_lowercase)
        .take(RECENT)
        .collect()
}

#[cfg(test)]
#[path = "hsv_tests.rs"]
mod tests;
