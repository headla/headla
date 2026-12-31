//! The transforms of the `/assets` route (issue #3): a width, a height, how the picture fills them (`fit`), a crop and the format of the answer, asked for
//! in the query. The numbers are checked, the transform is a key a cache can use, and the work is done on an [`Image`]. Which formats can be
//! read and written is the registry of picture codecs in `headla-services` (issue #287); a picture of another format is served as it is.

use super::format::{name, quality};
use super::png::Image;

/// The most pixels along a side that can be asked for.
pub const MOST_SIDE: u32 = 4096;

/// How a picture fills the width and the height asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Fill both, cutting what overflows (the middle is kept).
    Cover,
    /// Fit inside both, keeping the proportions (the answer may be smaller on one side).
    Contain,
    /// As `Contain`, and never larger than the picture.
    Inside,
}

/// What to do to a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transform {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fit: Fit,
    /// The part kept first: left, top, width, height.
    pub crop: Option<(u32, u32, u32, u32)>,
    /// The name of the format of the answer (`webp`, or `auto`); None: the picture's own.
    pub format: Option<String>,
    /// The quality of the answer (1 to 100) for a format that has one; None: the default.
    pub quality: Option<u8>,
    /// The `Accept` header of the request, which `format=auto` reads.
    pub accept: String,
}

fn side(name: &str, text: &str) -> Result<u32, String> {
    text.parse::<u32>()
        .ok()
        .filter(|n| (1..=MOST_SIDE).contains(n))
        .ok_or_else(|| format!("{name} has to be a whole number from 1 to {MOST_SIDE}."))
}

fn crop(text: &str) -> Result<(u32, u32, u32, u32), String> {
    let wrong = || "crop has to be four whole numbers: left, top, width, height.".to_string();
    let n: Vec<u32> = text
        .split(',')
        .map(|p| p.trim().parse::<u32>().map_err(|_| wrong()))
        .collect::<Result<_, _>>()?;
    match n[..] {
        [x, y, w, h] if w > 0 && h > 0 => Ok((x, y, w, h)),
        _ => Err(wrong()),
    }
}

fn fit(value: &str) -> Result<Fit, String> {
    match value {
        "cover" => Ok(Fit::Cover),
        "contain" => Ok(Fit::Contain),
        "inside" => Ok(Fit::Inside),
        _ => Err("fit has to be cover, contain or inside.".into()),
    }
}

impl Transform {
    /// The transform a query asks for (`width`, `height`, `fit`, `crop=x,y,w,h`, `format`, `quality`); None when it asks for no size, no
    /// crop and no format (`fit` and `quality` alone change nothing). An error says what is wrong.
    pub fn parse(pairs: &[(String, String)]) -> Result<Option<Transform>, String> {
        let mut t = Transform {
            width: None,
            height: None,
            fit: Fit::Cover,
            crop: None,
            format: None,
            quality: None,
            accept: String::new(),
        };
        let mut any = false;
        for (key, value) in pairs {
            match key.as_str() {
                "width" => t.width = Some(side("width", value)?),
                "height" => t.height = Some(side("height", value)?),
                "fit" => t.fit = fit(value)?,
                "crop" => t.crop = Some(crop(value)?),
                "format" => t.format = Some(name(value)?),
                "quality" => t.quality = Some(quality(value)?),
                _ => continue,
            }
            any |= matches!(key.as_str(), "width" | "height" | "crop" | "format");
        }
        Ok(any.then_some(t))
    }

    /// This transform for a request with this `Accept` header (what `format=auto` reads).
    pub fn accepting(mut self, accept: &str) -> Transform {
        self.accept = accept.to_string();
        self
    }

    /// The size a picture of size `from` has after this transform.
    pub fn size(&self, from: (u32, u32)) -> (u32, u32) {
        let from = self.crop.map_or(from, |(_, _, w, h)| (w, h));
        if self.width.is_none() && self.height.is_none() {
            return from;
        }
        sizes(from, self).1
    }

    /// A name for this transform that a cache can use as part of a key: the same transform always has the same one. The format is not in it:
    /// the copy's key ends with the format it is written in (`auto` settled first). The quality is the one the copy is written at, so
    /// the caller settles it first too: None for a format that has none.
    pub fn key(&self) -> String {
        let n = |v: Option<u32>| v.map_or("-".to_string(), |v| v.to_string());
        let crop = self
            .crop
            .map_or("-".to_string(), |(x, y, w, h)| format!("{x}.{y}.{w}.{h}"));
        let quality = self.quality.map_or(String::new(), |q| format!("-q{q}"));
        format!(
            "w{}-h{}-{:?}-c{crop}{quality}",
            n(self.width),
            n(self.height),
            self.fit
        )
        .to_lowercase()
    }
}

/// The part of the picture inside the rectangle (an error when the rectangle is not inside the picture). Its rows move to the front of the
/// pixels, and the rest is let go, so the picture and its part are never held side by side (issue #1191).
fn cut(mut img: Image, (x, y, w, h): (u32, u32, u32, u32)) -> Result<Image, String> {
    if x.checked_add(w).is_none_or(|r| r > img.width)
        || y.checked_add(h).is_none_or(|b| b > img.height)
    {
        return Err(format!(
            "crop is outside the picture, which is {} by {} pixels.",
            img.width, img.height
        ));
    }
    let (wide, row) = (img.width as usize * 4, w as usize * 4);
    for n in 0..h as usize {
        let from = (y as usize + n) * wide + x as usize * 4;
        img.rgba.copy_within(from..from + row, n * row);
    }
    img.rgba.truncate(h as usize * row);
    img.rgba.shrink_to_fit();
    Ok(Image {
        width: w,
        height: h,
        rgba: img.rgba,
    })
}

/// The size a picture of `from` gets for `t`: (the size it is scaled to, the size that is kept after the cut).
fn sizes(from: (u32, u32), t: &Transform) -> ((u32, u32), (u32, u32)) {
    let (sw, sh) = (f64::from(from.0), f64::from(from.1));
    let round = |v: f64| (v.round() as u32).clamp(1, MOST_SIDE);
    let (tw, th) = match (t.width, t.height) {
        (Some(w), Some(h)) => (f64::from(w), f64::from(h)),
        (Some(w), None) => (f64::from(w), f64::from(w) * sh / sw),
        (None, Some(h)) => (f64::from(h) * sw / sh, f64::from(h)),
        (None, None) => (sw, sh),
    };
    let scale = match t.fit {
        Fit::Cover => (tw / sw).max(th / sh),
        Fit::Contain => (tw / sw).min(th / sh),
        Fit::Inside => (tw / sw).min(th / sh).min(1.0),
    };
    let scaled = (round(sw * scale), round(sh * scale));
    match t.fit {
        Fit::Cover => (scaled, (round(tw).min(scaled.0), round(th).min(scaled.1))),
        _ => (scaled, scaled),
    }
}

/// The picture averaged down by whole factors (a box filter), so that a large picture shrunk a lot is not left with jagged edges.
/// Factors of one leave it as it is.
fn shrink(img: Image, (fx, fy): (u32, u32)) -> Image {
    if (fx, fy) == (1, 1) {
        return img;
    }
    let (w, h) = ((img.width / fx).max(1), (img.height / fy).max(1));
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u64; 4];
            for dy in 0..fy {
                for dx in 0..fx {
                    let at = (((y * fy + dy) * img.width + x * fx + dx) * 4) as usize;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += u64::from(img.rgba[at + c]);
                    }
                }
            }
            rgba.extend(sum.iter().map(|s| (s / u64::from(fx * fy)) as u8));
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// The picture scaled to this size by bilinear sampling.
fn scale(img: &Image, (w, h): (u32, u32)) -> Image {
    let (rx, ry) = (
        f64::from(img.width) / f64::from(w),
        f64::from(img.height) / f64::from(h),
    );
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        let fy = ((f64::from(y) + 0.5) * ry - 0.5).clamp(0.0, f64::from(img.height - 1));
        let (y0, wy) = (fy.floor() as u32, fy.fract());
        let y1 = (y0 + 1).min(img.height - 1);
        for x in 0..w {
            let fx = ((f64::from(x) + 0.5) * rx - 0.5).clamp(0.0, f64::from(img.width - 1));
            let (x0, wx) = (fx.floor() as u32, fx.fract());
            let x1 = (x0 + 1).min(img.width - 1);
            let at = |xx: u32, yy: u32, c: usize| {
                f64::from(img.rgba[((yy * img.width + xx) * 4) as usize + c])
            };
            for c in 0..4 {
                let top = at(x0, y0, c) * (1.0 - wx) + at(x1, y0, c) * wx;
                let bottom = at(x0, y1, c) * (1.0 - wx) + at(x1, y1, c) * wx;
                rgba.push((top * (1.0 - wy) + bottom * wy).round() as u8);
            }
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// The part of the picture that `t` keeps first; the rest is let go here, before more is made of it.
fn cropped(img: Image, t: &Transform) -> Result<Image, String> {
    match t.crop {
        Some(part) => cut(img, part),
        None => Ok(img),
    }
}

/// Do what `t` says to a picture. Without a width and a height it keeps the size it has (after the crop). It takes the picture, so a large one is
/// never held twice (issue #1072).
pub fn apply(img: Image, t: &Transform) -> Result<Image, String> {
    let src = cropped(img, t)?;
    if t.width.is_none() && t.height.is_none() {
        return Ok(src);
    }
    let (to, keep) = sizes((src.width, src.height), t);
    let by = ((src.width / to.0).max(1), (src.height / to.1).max(1));
    let scaled = scale(&shrink(src, by), to);
    if keep == to {
        return Ok(scaled);
    }
    // Cover: keep the middle.
    cut(
        scaled,
        ((to.0 - keep.0) / 2, (to.1 - keep.1) / 2, keep.0, keep.1),
    )
}

#[cfg(test)]
#[path = "transform_tests.rs"]
mod tests;
