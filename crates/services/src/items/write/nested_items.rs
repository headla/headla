//! The items a relation field makes or changes, planned as a request for each of them would write it: the change of a file goes through
//! [`files::as_written`] and gets a name that fits its type (issue #1626), a new file is refused, because only an upload brings its bytes
//! (issue #1699), and an item of any other collection is planned as it was sent. Every nested item of a batch is planned here.

use super::super::ItemService;
use super::graph::Batch;
use crate::files;
use headla_core::*;
use headla_db::Reader;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;

/// `sent`, the change of a file through a relation field, without the key that says which file it is.
fn without_key(sent: &Value) -> Value {
    let fields = sent.as_object().into_iter().flatten();
    let changed = fields.filter(|(name, _)| *name != "id");
    Value::Object(changed.map(|(k, v)| (k.clone(), v.clone())).collect())
}

impl ItemService {
    /// Plan the item `sent` of `coll` that the relation field `field` makes, as [`plan_create`](Self::plan_create) does. A new file is refused
    /// at `field`, once the caller is found to hold the right to add files, so the refusal tells nothing to anybody else.
    pub(super) async fn plan_nested_create(
        &self,
        b: &mut Batch,
        (field, coll): (&str, &str),
        sent: &Value,
        back: Option<(&Field, KeyRef)>,
    ) -> ApiResult<usize> {
        b.writable(coll, privileges::INSERT)?;
        if coll == files::COLLECTION {
            return Err(ApiError::field(
                field,
                "Upload the file first, then link its id.",
            ));
        }
        Box::pin(self.plan_create(b, coll, sent, back)).await
    }

    /// Plan the changes `list` of items of `coll` that a relation field asks for, each as [`plan_update`](Self::plan_update) does. `back` is
    /// the owner that each of them gets with its change.
    pub(super) async fn plan_nested_updates(
        &self,
        b: &mut Batch,
        coll: &str,
        list: Vec<(Key, &Value)>,
        back: Option<(&Field, KeyRef)>,
    ) -> ApiResult<()> {
        let list = match coll {
            files::COLLECTION => self.files_as_written(b, list).await?,
            _ => list
                .into_iter()
                .map(|(id, u)| (id, Cow::Borrowed(u)))
                .collect(),
        };
        for (id, change) in list {
            Box::pin(self.plan_update(b, coll, id, &change, back)).await?;
        }
        Ok(())
    }

    /// The changes `list` of files as they may be written, each name with an ending of the type found when its file was uploaded: this service
    /// has no store to read the bytes from. The types are read at once. A file that is not there is left to its change to refuse, so
    /// the answer is the one for a file that is hidden from the caller. An empty list needs no right: a change that only links or
    /// unlinks files comes here too.
    async fn files_as_written<'a>(
        &self,
        b: &Batch,
        list: Vec<(Key, &'a Value)>,
    ) -> ApiResult<Vec<(Key, Cow<'a, Value>)>> {
        if list.is_empty() {
            return Ok(vec![]);
        }
        b.writable(files::COLLECTION, privileges::UPDATE)?;
        let mut changes = vec![];
        for (id, sent) in list {
            let change = files::as_written(files::COLLECTION, &without_key(sent))?.into_owned();
            changes.push((id, change));
        }
        let named = changes.iter().filter(|(_, c)| c.get("filename").is_some());
        let types = self.types_of(b, named.map(|(id, _)| *id).collect()).await?;
        for (id, change) in &mut changes {
            files::fit_name(change, types.get(id).map_or("", String::as_str));
        }
        let owned = changes.into_iter().map(|(id, c)| (id, Cow::Owned(c)));
        Ok(owned.collect())
    }

    /// The type each of the files `ids` was found to have when it was uploaded.
    async fn types_of(&self, b: &Batch, ids: Vec<Key>) -> ApiResult<HashMap<Key, String>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let reader = Reader {
            snap: &b.access.snap,
            caller: &Caller::system(None),
        };
        let keep = Keep::columns(&["id", "type"]);
        let wanted = (ids.as_slice(), &keep);
        let found = self
            .items
            .by_ids(&reader, files::COLLECTION, wanted)
            .await?;
        let typed = |file: &Item| Some((pk(file)?, file.get("type")?.as_str()?.to_string()));
        Ok(found.iter().filter_map(typed).collect())
    }
}
