//! Files (issue #3): the vocabulary of uploads and downloads that needs no database and no network: what a file is (`sniff`), what may be uploaded
//! (`limits`), names (`name`, with the endings each type may have in `endings`, issue #1494), and the picture transforms of the `/assets` route (`transform`, on the PNG reader of `png`, the writer of `png_write` and the DEFLATE
//! reader of `inflate`; the formats of an answer in `format` and its colour profile in `profile`, issue #287; what the code tables of a lossless WebP take in `lossless`, issue #1083). `private` writes a file to the disk of the server for Headla's own account only. Files themselves are the items of the collection `files`, so grants and row policies apply to them as to any collection.

pub mod definition;
pub mod endings;
pub mod form;
pub mod format;
pub mod inflate;
pub mod limits;
pub mod lossless;
pub mod media;
pub mod name;
pub mod png;
mod png_write;
#[cfg(feature = "server")]
pub mod private;
pub mod profile;
pub mod sniff;
pub mod transform;

#[cfg(test)]
mod vectors;

pub use form::multipart;
pub use limits::Limits;
pub use sniff::{jpeg_needs_more, sniff, Sniffed};
pub use transform::Transform;

/// The collection that holds the metadata of every file.
pub const COLLECTION: &str = "files";

/// The fields every file has; a project may add its own beside them.
pub const OWN_FIELDS: [&str; 12] = [
    "id",
    "title",
    "filename",
    "type",
    "size",
    "width",
    "height",
    "checksum",
    "description",
    "storage",
    "uploaded_by",
    "date_created",
];

/// Is `field` one that every file has, and not one the project added?
pub fn is_own_field(field: &str) -> bool {
    OWN_FIELDS.contains(&field)
}

/// The pictures a browser draws on its own and that cannot run script.
const PICTURES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// The types `sniff` finds that a browser only saves.
const SAVED: [&str; 3] = ["application/pdf", "application/zip", "text/plain"];

/// The type of a file whose bytes are of no kind Headla knows.
pub const UNKNOWN_TYPE: &str = "application/octet-stream";

/// Every media type a file or its resized copy is sent as (issue #1242): the API document lists them for `/assets`.
pub fn served_types() -> impl Iterator<Item = &'static str> {
    let known = PICTURES.into_iter().chain(media::PLAYED).chain(SAVED);
    known.chain([UNKNOWN_TYPE])
}

/// A type a browser draws on its own and that cannot run script: such a file is served inline, any other is a download.
pub fn is_safe_image(content_type: &str) -> bool {
    PICTURES.contains(&content_type)
}

/// May a browser show this type in the page and not only save it: a safe picture, or video or audio it plays (issue #964)? Any other type is
/// a download.
pub fn is_inline(content_type: &str) -> bool {
    is_safe_image(content_type) || media::plays(content_type)
}
