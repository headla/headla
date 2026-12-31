//! The colour profile (ICC) of a picture (issue #287): it says what the numbers of the pixels mean, so a resized copy carries the profile of its
//! original, or a photo in a wide colour space (Display P3) would come back with other colours. Here: which profiles a copy may carry, and
//! what a PNG says before its pixels (its profile, and whether it is an animation). The other formats are read in `headla-services`.

use super::inflate::zlib;
use super::png::chunks;

/// The longest profile a copy carries: a profile of a camera or a screen has a few hundred bytes to a few kilobytes, one of a printer up to
/// about a megabyte.
pub const MOST_PROFILE: usize = 2 * 1024 * 1024;

/// May a copy carry this profile? Its pixels are RGB, so a profile for other colours (the inks of a CMYK picture, a gray one) would be wrong for
/// them; one that is too long or too short to say its colours is left out too.
pub fn fits(profile: &[u8]) -> bool {
    profile.len() <= MOST_PROFILE && profile.get(16..20) == Some(b"RGB ")
}

/// The body of the first chunk of this kind before the pixels of a PNG.
fn before_pixels<'a>(bytes: &'a [u8], wanted: &[u8; 4]) -> Option<&'a [u8]> {
    chunks(bytes)
        .map_while(Result::ok)
        .take_while(|(kind, _)| *kind != b"IDAT")
        .find_map(|(kind, body)| (kind == wanted).then_some(body))
}

/// The profile of a PNG: the chunk holds a name, a zero, a zero for the way it is packed, and the packed profile.
pub fn of_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let body = before_pixels(bytes, b"iCCP")?;
    let end = body.iter().position(|b| *b == 0)?;
    zlib(body.get(end + 2..)?, MOST_PROFILE)
}

/// Does this PNG hold an animation (its `acTL` chunk comes before the pixels)?
pub fn png_moves(bytes: &[u8]) -> bool {
    before_pixels(bytes, b"acTL").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::png::{decode, encode, encode_in, Image};

    fn dot() -> Image {
        Image {
            width: 1,
            height: 1,
            rgba: vec![9, 8, 7, 255],
        }
    }

    /// The start of a profile for these colours, `len` bytes long.
    fn profile(colours: &[u8; 4], len: usize) -> Vec<u8> {
        let mut p = vec![1; len];
        p[16..20].copy_from_slice(colours);
        p
    }

    #[test]
    fn a_png_gives_back_the_profile_it_was_written_with_and_the_same_pixels() {
        let p = profile(b"RGB ", 600);
        let png = encode_in(&dot(), Some(&p));
        assert_eq!(of_png(&png), Some(p));
        assert_eq!(decode(&png), Ok(dot()));
        assert_eq!(of_png(&encode(&dot())), None);
        for cut in 0..png.len() {
            let _ = of_png(&png[..cut]);
        }
    }

    #[test]
    fn a_profile_for_other_colours_or_a_too_long_one_is_left_out() {
        assert!(fits(&profile(b"RGB ", MOST_PROFILE)));
        assert!(!fits(&profile(b"RGB ", MOST_PROFILE + 1)));
        assert!(!fits(&profile(b"CMYK", 600)));
        assert!(!fits(&profile(b"GRAY", 600)));
        assert!(!fits(b"short"));
        assert_eq!(MOST_PROFILE, 2_097_152, "2 MiB");
        let long = encode_in(&dot(), Some(&profile(b"RGB ", MOST_PROFILE + 1)));
        assert_eq!(of_png(&long), None, "never unpacked past the limit");
    }

    #[test]
    fn a_png_with_an_animation_says_so_before_its_pixels() {
        let still = encode(&dot());
        assert!(!png_moves(&still));
        // The head chunk ends at byte 33; `acTL` follows it with the number of frames and of plays.
        let control = [
            &[0, 0, 0, 8][..],
            b"acTL",
            &[0, 0, 0, 2, 0, 0, 0, 0],
            &[0; 4],
        ]
        .concat();
        let moving = [&still[..33], &control, &still[33..]].concat();
        assert!(png_moves(&moving));
    }
}
