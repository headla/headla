//! What the camera wrote beside a picture (issue #1515): a photo of a phone says where and when it was taken and with which device, and whoever may
//! read the file could read that too. An upload is kept without these data unless the project asks for them (the setting `keep_camera_data`).
//!
//! Each codec of `super::codecs` says what the next block of its format is and what becomes of it; [`rewrite`] does it, inside the memory the file
//! has already (the memory for uploads is counted, `super::intake`). A codec names the blocks a picture is made of and lets go of every other one,
//! so a block nobody here knows is not kept by mistake.

use super::{codecs, FileService};
use headla_core::ApiResult;
use image::metadata::Orientation;

/// What becomes of a block of a picture file.
#[derive(Debug, PartialEq, Eq)]
pub enum Fate {
    Keep,
    Drop,
    /// It is kept as these bytes.
    Replace(Vec<u8>),
    /// It is kept, and nothing after it belongs to the picture: phones put previews, short films and more data there.
    Last,
}

/// The file `bytes` with every block after the first `head` bytes treated as `next` says: it is given the rest of the file, and answers the length
/// of the block the rest starts with and its fate, or None when no block starts there (the rest is dropped then). A block that is cut short is kept
/// as far as it goes: browsers draw such a picture down to the cut.
pub fn rewrite(
    mut bytes: Vec<u8>,
    head: usize,
    next: fn(&[u8]) -> Option<(usize, Fate)>,
) -> Vec<u8> {
    let mut read = head.min(bytes.len());
    let mut written = read;
    // A block has a byte at least, so there are never more of them than bytes, and no file can keep this loop going.
    for _ in 0..bytes.len() {
        let Some((len, fate)) = next(&bytes[read..]) else {
            break;
        };
        let end = read.saturating_add(len).min(bytes.len());
        match &fate {
            Fate::Drop => {}
            // What is written never passes what is read. A block too short for its new bytes has no room for anything but what they say.
            Fate::Replace(new) if new.len() <= end - read => {
                bytes[written..written + new.len()].copy_from_slice(new);
                written += new.len();
            }
            Fate::Keep | Fate::Last | Fate::Replace(_) => {
                bytes.copy_within(read..end, written);
                written += end - read;
            }
        }
        read = end;
        if fate == Fate::Last {
            break;
        }
    }
    bytes.truncate(written);
    bytes
}

/// The EXIF block that says the turn of the photo as `exif` says it, and nothing else; None when `exif` says none. Some programs start the block
/// with the name it has in a JPEG, whatever the format is.
pub fn turn(exif: &[u8]) -> Option<Vec<u8>> {
    let block = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let turn = Orientation::from_exif_chunk(block)?.to_exif();
    // The high byte first; one list at byte 8 with one entry: tag 0x0112, one number of 16 bits; no list after it.
    let start = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0";
    Some([&start[..], &[turn], &[0; 6]].concat())
}

impl FileService {
    /// The bytes to keep of an uploaded file of type `media`: a picture loses its camera data, unless the project keeps them.
    pub(super) async fn without_camera_data(
        &self,
        bytes: Vec<u8>,
        media: &str,
    ) -> ApiResult<Vec<u8>> {
        let Some(codec) = codecs::of_type(media) else {
            return Ok(bytes);
        };
        if self.settings.get().await?.keep_camera_data {
            return Ok(bytes);
        }
        Ok(codec.without_camera_data(bytes))
    }
}

#[cfg(test)]
#[path = "camera_tests.rs"]
mod tests;
