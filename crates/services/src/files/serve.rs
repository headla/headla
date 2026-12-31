//! What goes out (issue #3): the bytes of a file for a caller who may read it, with the type the bytes have (never the one that was claimed or
//! stored), whether a browser may show it in the page, and, when asked, a resized copy that is made once and kept beside the original.

use super::codecs::{self, PictureCodec, MOST_PIXELS};
use super::content::{Content, CHUNK};
use super::{storage, unkept, FileService, COLLECTION};
use crate::shared::crud::CrudService;
use crate::shared::room::share_of;
use headla_core::files::{
    is_inline, is_safe_image, jpeg_needs_more, name, profile, sniff, transform, Sniffed, Transform,
    UNKNOWN_TYPE,
};
use headla_core::*;
use sha2::{Digest, Sha256};
use std::time::Instant;

/// A file ready to be sent.
#[derive(Debug, Clone)]
pub struct Served {
    /// The bytes, read a chunk at a time when they are sent.
    pub content: Content,
    pub content_type: String,
    /// The name a download is saved under; it has an ending of the type that is sent (issue #1494).
    pub filename: String,
    /// May a browser show it in the page (a picture that cannot run script, or video or audio it plays) and not only save it?
    pub inline: bool,
    /// Names these bytes: the same for the same file and transform, until the file is replaced.
    pub etag: String,
    /// What became of the transform that was asked for: `applied`, or `unsupported` when the picture is of a kind that is sent as it is.
    pub transform: Option<&'static str>,
}

/// How many of the first bytes of a file are read at a time to tell what it is: enough for the header of every kind `sniff` knows, and for the
/// size of a JPEG after the usual metadata.
const SNIFFED: u64 = 1024 * 1024;

/// The most bytes read to tell what a file is, whatever the upload limit: a JPEG whose metadata is longer is sent as bytes of no known type,
/// and a broken one (it starts as a JPEG and has no frame) never makes a request read more (issue #289).
pub const SNIFF_MOST: u64 = 4 * SNIFFED;

/// The largest picture that is read whole to be resized: a fixed cap that does not follow the upload limit, so one resize request never holds
/// more than this in memory (issue #289).
pub const RESIZE_MOST: u64 = 64 * 1024 * 1024;

fn missing() -> ApiError {
    ApiError::not_found("File not found.")
}

pub(super) fn etag(key: &str, variant: &str) -> String {
    let digest = Sha256::digest(format!("{key}|{variant}").as_bytes());
    let hex: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("\"{hex}\"")
}

/// The codec that reads a picture and the one that writes its copy (issue #287).
type Codecs = (&'static dyn PictureCodec, &'static dyn PictureCodec);

/// A picture of which a copy is asked for.
#[derive(Clone, Copy)]
struct Picture<'a> {
    /// The key its bytes are kept under.
    key: &'a str,
    /// Its width and height, when its first bytes say them.
    size: Option<(u32, u32)>,
    /// In whose share of the memory a copy counts that is not kept (`super::unkept`).
    who: &'a str,
}

/// The picture read by the first codec, transformed, and written by the second with the colour profile of the original.
fn resized(bytes: &[u8], t: &Transform, (from, to): Codecs) -> ApiResult<Vec<u8>> {
    let picture = from.decode(bytes).map_err(|e| {
        ApiError::UnsupportedMediaType(format!("This picture cannot be resized: {e}."))
    })?;
    let out = transform::apply(picture, t).map_err(ApiError::invalid_query)?;
    let profile = from.profile(bytes).filter(|p| profile::fits(p));
    to.encode(&out, profile.as_deref(), t.quality).map_err(|e| {
        ApiError::invalid_query(format!("The picture cannot be sent as {}: {e}.", to.id()))
    })
}

impl FileService {
    /// The copy of `picture` for `t`, read and written by `codecs`: the copy kept beside the file (its key ends with the id of the format it is
    /// written in), or one made now, when it is its turn, and kept while the picture has room for one more.
    async fn copy(&self, picture: Picture<'_>, t: Transform, codecs: Codecs) -> ApiResult<Content> {
        let copy_key = format!("{}.{}.{}", picture.key, t.key(), codecs.1.id());
        if !storage::valid_key(&copy_key) {
            return Err(ApiError::invalid_query("The transform is not valid."));
        }
        if let Some(copy) = self.kept_copy(&copy_key).await? {
            return Ok(copy);
        }
        // One request makes a copy; the others that ask for it meanwhile wait here, without a turn, and find it kept.
        let alone = self.making.of(&copy_key).lock_owned().await;
        if let Some(copy) = self.kept_copy(&copy_key).await? {
            return Ok(copy);
        }
        self.can_be_sent(picture, &t, codecs.1).await?;
        let turn = self.resizing.take(picture.size).await?;
        // Asked again: while this request waited, others may have taken the room.
        self.can_be_sent(picture, &t, codecs.1).await?;
        let bytes = self.original(picture.key).await?;
        // The work holds the turn and the lock of the copy: it goes on when the request is given up, its memory counts until it ends (issue #1072),
        // and nobody else makes the same copy before that (issue #1191).
        let work = move || (resized(&bytes, &t, codecs), turn, alone);
        let (made, _turn, _alone) = tokio::task::spawn_blocking(work)
            .await
            .map_err(|_| ApiError::internal("resizing failed"))?;
        self.sent(picture, copy_key, made?).await
    }

    /// Refuse a copy that would be neither kept nor sent, before the work of making it (issue #1579): the picture has no place left for it, and
    /// about as many bytes as it will have find no room in memory.
    async fn can_be_sent(
        &self,
        picture: Picture<'_>,
        t: &Transform,
        to: &dyn PictureCodec,
    ) -> ApiResult<()> {
        let pixels = picture.size.map_or(0, |size| {
            let (width, height) = t.size(size);
            // No copy has more pixels, and a crop outside the picture, which is refused later, may ask for any number.
            (u64::from(width) * u64::from(height)).min(u64::from(MOST_PIXELS))
        });
        let fits = self.unkept.fits(picture.who, to.likely(pixels, t.quality));
        let storage = self.storage.as_ref();
        if !fits && self.copies.full(storage, picture.key, Instant::now).await {
            return Err(ApiError::Unavailable(unkept::NO_ROOM.into()));
        }
        Ok(())
    }

    /// The whole picture under `key`. It is read whole to be resized, so one above a fixed cap is refused before it is read.
    async fn original(&self, key: &str) -> ApiResult<Vec<u8>> {
        let size = self.storage.size(key).await?.ok_or_else(missing)?;
        if size > RESIZE_MOST {
            return Err(ApiError::invalid_query(
                "This picture is too large to be resized; ask for it without a size.",
            ));
        }
        self.storage
            .get(key, RESIZE_MOST)
            .await?
            .ok_or_else(missing)
    }

    /// The answer that sends a copy just `made`, which is kept under `copy_key` when the picture has room for it. A copy past the most a picture
    /// has (issue #1493), or one that cannot be kept, is made again next time.
    async fn sent(
        &self,
        picture: Picture<'_>,
        copy_key: String,
        made: Vec<u8>,
    ) -> ApiResult<Content> {
        let storage = self.storage.as_ref();
        let room = self.copies.room(storage, picture.key, Instant::now);
        let kept = room.await && storage.put(&copy_key, made.clone()).await.is_ok();
        if !kept {
            return self.unkept.content(made, picture.who);
        }
        // A whole photo written as a PNG has 150 MB and more: an answer that is read slowly does not hold it, but reads it back a chunk at a time.
        // The store is not asked for the size of what it just kept: that could fail, and the copy is made.
        let size = made.len() as u64;
        if size > CHUNK {
            let (storage, key) = (self.storage.clone(), copy_key);
            return Ok(Content::Kept { storage, key, size });
        }
        Ok(Content::Held(made))
    }

    /// The copy kept under this key, read a chunk at a time when it is sent, or None when there is none.
    async fn kept_copy(&self, key: &str) -> ApiResult<Option<Content>> {
        let (storage, key) = (self.storage.clone(), key.to_string());
        let size = storage.size(&key).await?;
        Ok(size.map(|size| Content::Kept { storage, key, size }))
    }

    /// The first bytes of the `size` bytes under `key` that tell what they are: [`SNIFFED`] bytes, and for a JPEG whose size comes later (its
    /// metadata is longer), more, [`SNIFFED`] at a time, up to [`SNIFF_MOST`].
    async fn head(&self, key: &str, size: u64) -> ApiResult<Vec<u8>> {
        let most = size.min(SNIFF_MOST);
        let mut head = Vec::new();
        loop {
            let at = head.len() as u64;
            let len = SNIFFED.min(most.saturating_sub(at));
            let more = self.storage.read_range(key, at, len).await?;
            let more = more.ok_or_else(missing)?;
            let ended = more.is_empty();
            head.extend(more);
            if ended || head.len() as u64 >= most || !jpeg_needs_more(&head) {
                return Ok(head);
            }
        }
    }

    /// The bytes under `key` as they are kept, what they are, read from their first bytes only (issue #289), and those first bytes.
    pub(super) async fn kept(&self, key: String) -> ApiResult<(Content, Option<Sniffed>, Vec<u8>)> {
        let size = self.storage.size(&key).await?.ok_or_else(missing)?;
        let head = self.head(&key, size).await?;
        let storage = self.storage.clone();
        Ok((Content::Kept { storage, key, size }, sniff(&head), head))
    }

    /// File `id` for `caller`, transformed when `t` changes something and the picture is a still one that a codec reads (`super::codecs`).
    /// `download` asks for a save, not a show. `has` tells whether the request names this tag as that of bytes it has: a copy is not made for one that
    /// does, and its content is [`Content::Unmade`] (issue #1579).
    pub async fn serve(
        &self,
        id: i64,
        t: Option<Transform>,
        download: bool,
        caller: &Caller,
        has: impl Fn(&str) -> bool,
    ) -> ApiResult<Served> {
        let a = self.access().await?;
        a.collection(COLLECTION).ok_or_else(ApiError::forbidden)?;
        a.require(caller, COLLECTION, "select")?;
        let item = self.get(id, caller).await?;
        let (key, uploaded_as) = self.key_and_type(id).await?;
        let (mut content, found, head) = self.kept(key.clone()).await?;
        // What the bytes are decides what is sent, whatever the item says.
        let (mut ct, size) = found.map_or((UNKNOWN_TYPE, None), |s| (s.content_type, s.size));
        let (mut done, mut variant) = (None, String::new());
        if let Some(t) = t {
            let codecs =
                codecs::pair(&t, ct, size.unwrap_or_default()).map_err(ApiError::invalid_query)?;
            if codecs.is_some_and(|(from, to)| codecs::changes_nothing(&t, from, to)) {
                // The original bytes, under the tag they have without a transform.
            } else if let Some(codecs) = codecs.filter(|(from, _)| !from.moves(&head)) {
                // The quality the copy is written at names it, so equal copies are kept once.
                let quality = codecs.1.quality(t.quality);
                let t = Transform { quality, ..t };
                variant = format!("{}.{}", t.key(), codecs.1.id());
                content = if has(&etag(&key, &variant)) {
                    Content::Unmade
                } else {
                    let (key, who) = (key.as_str(), &share_of(caller));
                    self.copy(Picture { key, size, who }, t, codecs).await?
                };
                (ct, done) = (codecs.1.media_type(), Some("applied"));
            } else if is_safe_image(ct) {
                done = Some("unsupported");
            }
        }
        Ok(Served {
            inline: !download && is_inline(ct),
            content,
            content_type: ct.to_string(),
            // A file kept before issue #1494 may have a name that does not fit its bytes.
            filename: name::fitting_name(
                item["filename"].as_str().unwrap_or_default(),
                &[ct, &uploaded_as],
            ),
            etag: etag(&key, &variant),
            transform: done,
        })
    }
}
