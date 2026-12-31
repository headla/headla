//! Changing, restoring and deleting a file (issue #3): the metadata a person may edit (title, name, description and what the project added; the rest is
//! known from the bytes), and a delete that removes the item first, so a caller who may not delete leaves everything as it was, and then the bytes with their resized copies.

use super::definition::{is_fact, EDITABLE};
use super::{FileService, COLLECTION};
use crate::items::revisions::written_back;
use crate::items::ItemService;
use crate::shared::crud::CrudService;
use headla_core::files::{name, UNKNOWN_TYPE};
use headla_core::*;
use serde_json::{json, Map, Value};
use std::borrow::Cow;

/// The change `data` of an item of `coll` as it may be written. A change of a file is refused when it names what Headla knows from the bytes, and its
/// name and texts are cleaned; a field of the project, and an item of any other collection, is written as it was sent. Every way to change a
/// file goes through it: the change itself, a draft, a scheduled change, an older version that is put back (issue #1470) and a change through a
/// relation field of another item (issue #1626).
pub(crate) fn as_written<'a>(coll: &str, data: &'a Value) -> ApiResult<Cow<'a, Value>> {
    if coll != COLLECTION {
        return Ok(Cow::Borrowed(data));
    }
    let obj = data
        .as_object()
        .ok_or_else(|| ApiError::invalid_payload("Payload must be an object."))?;
    if let Some(key) = obj.keys().find(|k| is_fact(k)) {
        return Err(ApiError::field(
            key.clone(),
            "This field is known from the file and cannot be changed.",
        ));
    }
    let mut patch = Map::new();
    for (key, value) in obj {
        patch.insert(key.clone(), cleaned(key, value)?);
    }
    Ok(Cow::Owned(Value::Object(patch)))
}

/// The value `value` of the field `key` of a file as it is kept.
fn cleaned(key: &str, value: &Value) -> ApiResult<Value> {
    if !EDITABLE.contains(&key) {
        return Ok(value.clone());
    }
    let text = value.as_str().map(str::trim);
    Ok(match (key, text) {
        ("filename", Some(t)) => json!(name::clean_name(t)),
        ("title", Some(t)) => json!(t.chars().take(name::MOST).collect::<String>()),
        (_, Some(t)) => json!(t),
        (_, None) if value.is_null() && key != "filename" => Value::Null,
        _ => return Err(ApiError::field(key, "Has to be text.")),
    })
}

/// Give the name in `sent`, a change of a file from [`as_written`], an ending of the type `uploaded_as`, the one found when the file was uploaded
/// (empty when none is known). A change that names no name stays as it is.
pub(crate) fn fit_name(sent: &mut Value, uploaded_as: &str) {
    if let Some(name) = sent.get_mut("filename") {
        let fitting = name.as_str().map(|n| name::fitting_name(n, &[uploaded_as]));
        *name = json!(fitting);
    }
}

/// `sent`, a change of item `id` of `coll` from [`as_written`], with a name of a file that fits the type found when it was uploaded (issue #1494).
/// For a draft or a scheduled change that goes live: its service has no store to read the bytes from.
pub(crate) async fn with_fitting_name(
    items: &ItemService,
    (coll, id): (&str, Key),
    mut sent: Value,
) -> ApiResult<Value> {
    if coll != COLLECTION {
        return Ok(sent);
    }
    if sent.get("filename").is_some() {
        let system = Caller::system(None);
        let file = items.get(coll, id, &Query::default(), &system).await?;
        fit_name(&mut sent, file["type"].as_str().unwrap_or_default());
    }
    Ok(sent)
}

impl FileService {
    /// Change the title, the name, the description or the fields the project added of file `id` (see [`as_written`]); a field of the project is
    /// checked and written as that of any item (issue #1378).
    pub async fn update(&self, id: i64, data: &Value, caller: &Caller) -> ApiResult<Value> {
        let mut patch = as_written(COLLECTION, data)?.into_owned();
        if let Some(name) = patch["filename"].as_str() {
            patch["filename"] = json!(self.fitting(id, name, caller).await?);
        }
        self.items
            .update(COLLECTION, Key::from(id), &patch, caller)
            .await?;
        self.get(id, caller).await
    }

    /// `name` with an ending of the type the bytes of file `id` have (issue #1494). Who may not change files is refused before the bytes are read; a
    /// file that is not there is left to the change itself to refuse. When the store has no bytes or does not answer, the name goes by the type found
    /// at the upload: a change of a name needs no store, and what is sent with it is saved (issue #1626).
    async fn fitting(&self, id: i64, name: &str, caller: &Caller) -> ApiResult<String> {
        self.access().await?.require(caller, COLLECTION, "update")?;
        let (key, uploaded_as) = match self.key_and_type(id).await {
            Err(ApiError::NotFound(_)) => return Ok(name::clean_name(name)),
            known => known?,
        };
        let found = match self.kept(key).await {
            Ok((_, found, _)) => found,
            Err(ApiError::NotFound(_)) => None,
            Err(e) => {
                tracing::warn!(file = id, error = e.for_log(), "the store did not say what a renamed file is; its name goes by the type found at the upload");
                None
            }
        };
        let found = found.map_or(UNKNOWN_TYPE, |f| f.content_type);
        Ok(name::fitting_name(name, &[found, &uploaded_as]))
    }

    /// Put a version of file `id` back (issue #1436): the title, the name, the description and the fields the project added are written as
    /// [`update`](Self::update) writes them. What Headla knows from the bytes stays as it is, whatever the version says.
    pub async fn restore(&self, id: i64, version: i32, caller: &Caller) -> ApiResult<Value> {
        let key = Key::from(id);
        let (checked, mut data) = self
            .revisions
            .to_restore(COLLECTION, key, version, caller)
            .await?;
        if let Some(fields) = data.as_object_mut() {
            fields.retain(|name, _| !is_fact(name));
        }
        written_back(&checked, caller, self.update(id, &data, caller).await)
    }

    /// Delete file `id`: the item, then its bytes and copies. A file whose bytes are already gone is deleted all the same.
    pub async fn delete(&self, id: i64, caller: &Caller) -> ApiResult<()> {
        let key = self.key_of(id).await.ok();
        self.items.delete(COLLECTION, Key::from(id), caller).await?;
        match key {
            Some(key) => self.storage.forget(&key).await,
            None => Ok(()),
        }
    }
}
