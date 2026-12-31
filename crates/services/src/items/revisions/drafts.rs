//! Drafts (issue #26): changes to an item that are saved and not live. The API serves the item as it is until the draft is published, which is the
//! ordinary update by the person who publishes (their grants, the row policy and the validation apply then, and the publish is a new version).
//! A draft holds plain fields only: a field that has no column, or that makes or changes another item, cannot wait in a draft.

use super::{written_back, Checked, RevisionService};
use crate::files;
use crate::items::row::{payload, update_row};
use crate::items::write::Waited;
use crate::shared::clock::now_secs;
use headla_access::{checked_write, only_known, presets_for, sent_again, visible, Access};
use headla_core::items::revisions::{Draft, Kept};
use headla_core::model::types::FilterClass;
use headla_core::time::utc_of;
use headla_core::*;
use serde_json::{Map, Value};

/// What a draft or a scheduled change keeps of `data`: its fields, checked against the collection and the caller's write grants, and the
/// caller's presets for the fields it leaves out, named as such. A preset of the signed-in person or of now is filled in when the change is written
/// to the item, by the person who does that. Each field is a column that Headla does not fill in, holds a value the type takes, as it will be
/// written, and is not a nested item.
pub(super) fn kept(a: &Access, c: &Collection, caller: &Caller, data: &Value) -> ApiResult<Kept> {
    let data = files::as_written(&c.collection, data)?;
    let obj = payload(&data)?;
    let now = i64::try_from(now_secs()).unwrap_or(0);
    let filled = checked_write(a, c, caller, privileges::UPDATE, obj, now)?;
    let mut kept = filled.kept();
    if obj.is_empty() {
        return Err(ApiError::invalid_payload("Name at least one field."));
    }
    for (key, value) in &kept {
        let f = c
            .field(key)
            .ok_or_else(|| ApiError::field(key.clone(), "This field does not exist."))?;
        if f.is_auto() || !f.has_column() || (f.field_type.is_relation() && value.is_object()) {
            return Err(ApiError::field(
                key.clone(),
                "A draft holds only the plain fields of the item.",
            ));
        }
    }
    let row = update_row(c, &kept).map_err(|e| only_known(a, c, caller, e))?;
    as_written(row, &mut kept);
    Ok(Kept {
        fields: Value::Object(kept),
        presets: filled.kept_presets(),
    })
}

/// Give the fields of `kept` the values that `row`, worked out from them, writes to the item: who looks at them later sees what goes live and not
/// another way to send it (`"1"` for true, a time with an offset; issue #1936).
fn as_written(row: Row, kept: &mut Map<String, Value>) {
    for (f, value) in row {
        let (ColumnValue::Value(value), Some(kept)) = (value, kept.get_mut(&f.field)) else {
            continue;
        };
        let moment = value
            .as_str()
            .filter(|_| f.field_type.filter_class() == FilterClass::Date)
            .and_then(utc_of);
        *kept = moment.map_or_else(|| Value::clone(&value), Value::String);
    }
}

impl RevisionService {
    /// Save changes to an item as its draft (fields already in the draft are kept unless this names them again). Its `presets` are the fields
    /// that the caller's presets filled in now, those the caller may read.
    pub async fn save_draft(
        &self,
        coll: &str,
        id: Key,
        data: &Value,
        caller: &Caller,
    ) -> ApiResult<Draft> {
        let (a, c) = self.checked(coll, id, "update", caller).await?;
        let data = kept(&a, &c, caller, data)?;
        let user = Audit::new(caller, "update", coll, id.to_string()).user;
        let saved = self
            .repo
            .put_draft(coll, id, &data, user.as_deref())
            .await?;
        Ok(shown(saved, (&a, &c), caller))
    }

    /// The draft of an item, with the columns the caller may read; None when it has none.
    pub async fn draft(&self, coll: &str, id: Key, caller: &Caller) -> ApiResult<Option<Draft>> {
        let (a, c) = self.reading(coll, id, caller).await?;
        let draft = self.repo.draft(coll, id).await?;
        Ok(draft.map(|d| shown(d, (&a, &c), caller)))
    }

    /// Throw the draft away (404 when there is none).
    pub async fn discard_draft(&self, coll: &str, id: Key, caller: &Caller) -> ApiResult<()> {
        self.checked(coll, id, "update", caller).await?;
        if self.repo.drop_draft(coll, id).await? {
            Ok(())
        } else {
            Err(no_draft())
        }
    }

    /// Make the draft live: its fields are written to the item as an ordinary update by the caller, and the draft is gone. `seen` is the version
    /// the caller looked at: a draft with another one is refused, also when it is saved while the item is written, and nothing changes then.
    pub async fn publish_draft(
        &self,
        coll: &str,
        id: Key,
        seen: i64,
        caller: &Caller,
    ) -> ApiResult<()> {
        self.publish_for(coll, id, (seen, None), caller).await
    }

    /// [`publish_draft`](Self::publish_draft), for the scheduled change `schedule` when it is one, which is done with it.
    pub(super) async fn publish_for(
        &self,
        coll: &str,
        id: Key,
        (seen, schedule): (i64, Option<i64>),
        caller: &Caller,
    ) -> ApiResult<()> {
        let checked = self.checked(coll, id, "update", caller).await?;
        let draft = self.repo.draft(coll, id).await?.ok_or_else(no_draft)?;
        draft.is_as_seen(seen)?;
        let waited = Waited {
            draft: Some(seen),
            schedule,
        };
        let saved = (&draft.data, draft.presets.as_slice(), waited);
        self.write_saved(&checked, id, saved, caller).await
    }

    /// Write `data`, the fields of a draft or of a scheduled change, to the item as an ordinary update by the caller. Those that `presets`
    /// names were filled in when it was saved: the caller's presets of now take their place. `waited` is over with the write.
    pub(super) async fn write_saved(
        &self,
        checked: &Checked,
        id: Key,
        (data, presets, waited): (&Value, &[String], Waited),
        caller: &Caller,
    ) -> ApiResult<()> {
        let sent = Value::Object(sent_again(payload(data)?, presets));
        let coll = &checked.1.collection;
        // A draft from before a file had rules of its own may name a fact of the file, or a name that was never cleaned (issue #1470).
        let done = async {
            let sent = files::as_written(coll, &sent)?.into_owned();
            let sent = files::with_fitting_name(&self.items, (coll, id), sent).await?;
            self.items.change(coll, id, (&sent, waited), caller).await
        }
        .await;
        written_back(checked, caller, done)
    }
}

pub(super) fn no_draft() -> ApiError {
    ApiError::not_found("This item has no draft.")
}

/// The draft with only the columns the caller may read. When their publish of it would change others too, it says so and not which (issue #1884).
/// That publish writes what somebody sent to the draft and the caller's own presets of now, whether the draft holds them or not, and never what the
/// preset of somebody else filled in or a field that was deleted since (issue #1957).
fn shown(draft: Draft, (a, c): (&Access, &Collection), caller: &Caller) -> Draft {
    let seen = visible(&a.snap, c, caller, "select");
    let own = presets_for(a, c, caller, privileges::UPDATE);
    let held = draft.data.as_object().into_iter().flatten();
    let sent = held.map(|(f, _)| f).filter(|f| !draft.presets.contains(f));
    let unseen = |f: &String| c.field(f).is_some() && seen.field(f).is_none();
    Draft {
        hidden: sent.chain(own.keys()).any(unseen),
        data: only_readable(&draft.data, &seen),
        presets: (draft.presets.iter())
            .filter(|f| seen.field(f).is_some())
            .cloned()
            .collect(),
        ..draft
    }
}

/// The fields of `data` the caller may read.
pub(super) fn only_readable(data: &Value, seen: &Collection) -> Value {
    let kept = data.as_object().into_iter().flatten();
    Value::Object(
        kept.filter(|(k, _)| seen.field(k).is_some())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}
