//! The picture codecs of the transforms of the `/assets` route (issue #287): one module per format in this folder, each with `pub static
//! ENTRY` of a type that implements [`PictureCodec`]; the list is generated from the folder (`headla-registry-build`), so a new format is a
//! new file and edits no existing one. Its id is the name a query uses (`format=webp`). PNG is read and written by Headla's own code, JPEG and
//! WebP by the `image` crate (only those two codecs are built), through [`read_with`], which keeps the same limit for every format: a
//! picture over [`MOST_PIXELS`] is refused from its header, before its pixels are read.

use headla_core::files::format::{accepts, AUTO};
use headla_core::files::Transform;
use headla_core::{Entry, Registry};
use image::metadata::Orientation;
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageError, ImageFormat,
    ImageReader, ImageResult, Limits,
};
use std::io::Cursor;

pub use headla_core::files::png::Image;

include!(concat!(env!("OUT_DIR"), "/picture_codecs.rs"));

/// The most pixels a JPEG or WebP that is resized may have: 52 million, room for the photos of 24, 48 and 50 megapixels of common phones (issue
/// #1072). The pixels of all resizes at once stay under it too (`super::turns`), so it bounds their memory. The most memory and time a resize took, beside
/// the file itself, in a release build on a busy 32-core server (issue #1191), over JPEG (baseline, progressive, turned) and WebP (with and
/// without loss) pictures; "see-through" are WebP pictures with alpha, and "whole" is a picture that keeps its size, or nearly, in any format:
///
/// | Megapixels | 640 pixels wide, one | two at once | whole, one | two at once | see-through and whole, one | two at once |
/// |---|---|---|---|---|---|---|
/// | 16 | 121 MB, 0.6 s | 275 MB | 137 MB, 0.8 s | 296 MB | 166 MB, 1.0 s | 303 MB |
/// | 24 | 210 MB, 0.9 s | 420 MB | 213 MB, 1.3 s | 434 MB | 276 MB, 1.5 s | 435 MB |
/// | 48 | 464 MB, 2.0 s | 933 MB | 422 MB, 3.0 s | 830 MB | 497 MB, 3.5 s | 941 MB |
/// | 50 | 476 MB, 2.4 s | 977 MB | 436 MB, 3.4 s | 856 MB | 511 MB, 3.5 s | 980 MB |
/// | 64 | 609 MB, 3.6 s | 1,175 MB | 549 MB, 5.1 s | 1,087 MB | 652 MB, 5.2 s | 1,266 MB |
///
/// So a photo of more than half the limit is resized alone, and the total stays near 500 MB: 511 MB at 50 megapixels, which makes about 530 MB at the
/// limit. The most is taken while a lossy WebP with alpha is read, not while a copy is written. A PNG keeps the lower limit of its own reader
/// (`headla_core::files::png`): one of 16 bits takes 12 bytes a pixel only to be read, and phones do not write their photos as PNG.
pub const MOST_PIXELS: u32 = 52_000_000;

/// One picture format.
pub trait PictureCodec: Entry {
    /// The type of its bytes (`image/webp`).
    fn media_type(&self) -> &'static str;

    /// Is it what `format=auto` answers to a browser whose `Accept` header names it, for a picture of this size? A format that cannot hold
    /// that size is not: the caller did not ask for it.
    fn for_auto(&self, _size: (u32, u32)) -> bool {
        false
    }

    /// The quality a picture is written at when `asked` is asked for (None: nothing). None for a format written without loss, which has no
    /// quality: it is not part of the name of its copies.
    fn quality(&self, _asked: Option<u8>) -> Option<u8> {
        None
    }

    /// About how many bytes a copy of so many pixels takes at `quality`, said before it is made (issue #1579). A format that packs its pixels
    /// cannot know; it says what a photo usually takes.
    fn likely(&self, pixels: u64, quality: Option<u8>) -> u64;

    /// Is the picture that starts with `head` (its first bytes) an animation? It is sent as it is: a copy would be one still frame.
    fn moves(&self, _head: &[u8]) -> bool {
        false
    }

    /// The picture in `bytes`, turned the way its metadata says it is shown; an error says why it cannot be read.
    fn decode(&self, bytes: &[u8]) -> Result<Image, String>;

    /// The colour profile (ICC) in `bytes`, when they hold one.
    fn profile(&self, bytes: &[u8]) -> Option<Vec<u8>>;

    /// The picture file `bytes` without what the camera wrote beside the picture: the place, the time, the device, comments and previews (issue
    /// #1515). The picture data stay as they are, byte for byte, and so do the colour profile and the turn of the photo.
    fn without_camera_data(&self, bytes: Vec<u8>) -> Vec<u8>;

    /// The picture written in this format with the colour profile its pixels are in, at `quality` (1 to 100) when the format has one. An error
    /// says why this format cannot hold it.
    fn encode(
        &self,
        img: &Image,
        profile: Option<&[u8]>,
        quality: Option<u8>,
    ) -> Result<Vec<u8>, String>;
}

/// The built-in codecs as a registry of their own.
pub fn builtin() -> Registry<dyn PictureCodec> {
    Registry::new(entries())
}

/// The codec of pictures of type `media`, when one reads them.
pub fn of_type(media: &str) -> Option<&'static dyn PictureCodec> {
    builtin()
        .all()
        .iter()
        .copied()
        .find(|c| c.media_type() == media)
}

/// The codecs of `t` for a picture of type `from` and this `size`: the one that reads it and the one that writes the answer (the format asked for; for
/// `auto` one the browser accepts, else the picture's own; a picture of a format with loss stays in it when the other is written without loss,
/// because that copy of a photo is larger). None when no codec reads `from`; an error when `t` names a format none writes.
pub fn pair(
    t: &Transform,
    from: &str,
    size: (u32, u32),
) -> Result<Option<(&'static dyn PictureCodec, &'static dyn PictureCodec)>, String> {
    let all = builtin();
    let asked = match t.format.as_deref() {
        None | Some(AUTO) => None,
        Some(id) => Some(all.get(id).ok_or_else(|| {
            let names: Vec<&str> = all.ids().collect();
            format!("format has to be {} or {AUTO}.", names.join(", "))
        })?),
    };
    let Some(reader) = of_type(from) else {
        return Ok(None);
    };
    let auto = || {
        let lossy = |c: &dyn PictureCodec| c.quality(None).is_some();
        let wanted = |c: &&dyn PictureCodec| {
            c.for_auto(t.size(size))
                && accepts(&t.accept, c.media_type())
                && (lossy(*c) || !lossy(reader))
        };
        (t.format.as_deref() == Some(AUTO))
            .then(|| all.all().iter().copied().find(wanted))
            .flatten()
    };
    Ok(Some((reader, asked.or_else(auto).unwrap_or(reader))))
}

/// Does `t` change nothing in a picture read by `from` and written by `to`? It has that format already, and no size, no crop and no quality is
/// asked for (a quality is a change only in a format that has one). It is sent as it is: written again, a JPEG would lose detail.
pub fn changes_nothing(t: &Transform, from: &dyn PictureCodec, to: &dyn PictureCodec) -> bool {
    let quality = t.quality.and_then(|asked| to.quality(Some(asked)));
    from.id() == to.id()
        && t.width.is_none()
        && t.height.is_none()
        && t.crop.is_none()
        && quality.is_none()
}

/// The picture in `bytes` of type `media`, read by its codec.
pub fn decode(bytes: &[u8], media: &str) -> Result<Image, String> {
    of_type(media)
        .ok_or_else(|| format!("a picture of type {media} cannot be transformed"))?
        .decode(bytes)
}

fn too_large() -> String {
    format!(
        "it has more than {} million pixels",
        MOST_PIXELS / 1_000_000
    )
}

fn why(e: ImageError) -> String {
    match e {
        ImageError::Limits(_) => too_large(),
        _ => "it is damaged or not a picture of its type".into(),
    }
}

/// What the `image` crate may hold: the pixels of the largest picture allowed (four bytes each), and sides no longer than such a picture.
fn limits() -> Limits {
    let mut l = Limits::default();
    l.max_alloc = Some(u64::from(MOST_PIXELS) * 4);
    l.max_image_width = Some(MOST_PIXELS);
    l.max_image_height = l.max_image_width;
    l
}

/// The `image` crate's decoder of `format` on `bytes`; it has read the header only.
fn decoder(bytes: &[u8], format: ImageFormat) -> ImageResult<impl ImageDecoder + '_> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits());
    reader.into_decoder()
}

/// The picture in `bytes` read by the `image` crate's codec of `format`, refused from its header when it has more than [`MOST_PIXELS`] or
/// leaves its height out (a JPEG may say it after its pixels, and the decoder then takes memory for the largest one allowed), and
/// turned the way its EXIF orientation says (a phone stores a photo sideways and notes it there; the copy has no EXIF).
pub fn read_with(bytes: &[u8], format: ImageFormat) -> Result<Image, String> {
    let mut read = decoder(bytes, format).map_err(why)?;
    let (width, height) = read.dimensions();
    if width == 0 || height == 0 {
        return Err("it does not say its size".into());
    }
    if u64::from(width) * u64::from(height) > u64::from(MOST_PIXELS) {
        return Err(too_large());
    }
    // Metadata that cannot be read says nothing: the picture is shown as it is stored.
    let turn = read.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(read).map_err(why)?;
    picture.apply_orientation(turn);
    let rgba = picture.into_rgba8();
    Ok(Image {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// The colour profile in `bytes`, read by the `image` crate's codec of `format`.
pub fn profile_with(bytes: &[u8], format: ImageFormat) -> Option<Vec<u8>> {
    decoder(bytes, format).ok()?.icc_profile().ok().flatten()
}

/// `pixels` of `color`, `size` across and down, written by an encoder of the `image` crate with `profile`. It writes to memory, so what can
/// fail is a picture the format cannot hold.
pub fn write_with(
    mut encoder: impl ImageEncoder,
    pixels: &[u8],
    (width, height): (u32, u32),
    color: ExtendedColorType,
    profile: Option<&[u8]>,
) -> Result<(), String> {
    if let Some(p) = profile {
        let set = encoder.set_icc_profile(p.to_vec());
        set.map_err(|_| "this format cannot carry its colour profile")?;
    }
    let written = encoder.write_image(pixels, width, height, color);
    written.map_err(|_| "it is too wide or too high for this format".into())
}

#[cfg(test)]
#[path = "codecs_tests.rs"]
mod tests;
