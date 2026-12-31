//! Upload (issue #3): what is checked before a byte is kept (permission, size, what the bytes are, the types allowed) and what the item of the file
//! says; `super::keep` then makes the item and stores the bytes. Every upload records who made it: the signed-in person, or the person who made
//! the API token (issue #742).

use super::{FileService, Share, COLLECTION};
use crate::shared::crud::CrudService;
use headla_core::files::{name, sniff, Sniffed};
use headla_core::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// A file that came in.
#[derive(Debug, Default)]
pub struct Upload {
    /// The name the sender gave it (cleaned, and given an ending that fits the bytes, before it is kept).
    pub filename: String,
    pub bytes: Vec<u8>,
    /// What the library shows; the name without its ending when missing.
    pub title: Option<String>,
    pub description: Option<String>,
    /// The room its bytes take of the memory for uploads (`super::intake`); None when they did not come over a connection.
    pub share: Option<Share>,
}

/// Every upload records who made it (issue #742): a signed-in person, or the person who made the API token. A caller with no such
/// person is refused before a byte is kept; a token is told why.
pub(super) fn recorded_person(caller: &Caller) -> ApiResult<&str> {
    match (caller.recorded_person(), caller.kind()) {
        (Some(person), _) => Ok(person),
        (None, CallerKind::Token) => Err(ApiError::ForbiddenBecause(
            "This API token was made by no person, so a file it uploads would belong to nobody. Make a token while signed in to \
             upload files with it."
                .into(),
        )),
        (None, _) => Err(ApiError::forbidden()),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl FileService {
    /// What the bytes are, when the limits allow them (else the error that says why).
    pub(super) fn accepted(&self, bytes: &[u8]) -> ApiResult<Sniffed> {
        if bytes.is_empty() {
            return Err(ApiError::field("file", "The file is empty."));
        }
        if !self.limits.fits(bytes.len() as u64) {
            let most = self.limits.max_bytes;
            return Err(ApiError::field(
                "file",
                format!("The file is larger than the {most} bytes this project accepts."),
            ));
        }
        let found = sniff(bytes).ok_or_else(|| {
            ApiError::UnsupportedMediaType("This kind of file is not accepted.".into())
        })?;
        if !self.limits.allows(found.content_type) {
            let msg = format!(
                "Files of type {} are not accepted here.",
                found.content_type
            );
            return Err(ApiError::UnsupportedMediaType(msg));
        }
        Ok(found)
    }

    /// The fields of the item a new file makes.
    pub(super) fn metadata(up: &Upload, found: &Sniffed) -> Value {
        let filename = name::fitting_name(&up.filename, &[found.content_type]);
        let title = up.title.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let mut meta = json!({
            "filename": filename,
            "title": title.map_or_else(|| name::title_of(&filename), |t| t.chars().take(name::MOST).collect()),
            "type": found.content_type,
            "size": up.bytes.len(),
            "checksum": hex(&Sha256::digest(&up.bytes)),
        });
        if let (Some((w, h)), Some(obj)) = (found.size, meta.as_object_mut()) {
            obj.insert("width".into(), json!(w));
            obj.insert("height".into(), json!(h));
        }
        if let (Some(d), Some(obj)) = (
            up.description.as_deref().filter(|d| !d.trim().is_empty()),
            meta.as_object_mut(),
        ) {
            obj.insert("description".into(), json!(d));
        }
        meta
    }

    /// Whether this caller may upload: the grant on `files` and the person the file will belong to. Whoever takes the bytes over a
    /// connection asks this before the first one is read (issue #1488).
    pub async fn may_upload(&self, caller: &Caller) -> ApiResult<()> {
        let a = self.access().await?;
        a.collection(COLLECTION).ok_or_else(ApiError::forbidden)?;
        a.require(caller, COLLECTION, "insert")?;
        recorded_person(caller).map(|_| ())
    }

    /// Keep a file: check who it is from and what it is, take the camera data out of a photo, make its item, store its bytes. Returns the item as the caller may read it.
    pub async fn upload(&self, mut up: Upload, caller: &Caller) -> ApiResult<Value> {
        self.may_upload(caller).await?;
        let found = self.accepted(&up.bytes)?;
        up.bytes = self
            .without_camera_data(up.bytes, found.content_type)
            .await?;
        let meta = Self::metadata(&up, &found);
        let id = self.keep(meta, up.bytes, up.share, caller).await?;
        Ok(self
            .get(id, caller)
            .await
            .unwrap_or_else(|_| json!({"id": id})))
    }
}
