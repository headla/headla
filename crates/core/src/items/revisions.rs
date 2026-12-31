//! Revisions, drafts and scheduled changes of items (issue #26), as plain data: what a revision, a draft and a schedule are, how two versions of an
//! item are compared field by field, and what a request to schedule a change has to be. No database and no clock here (the caller gives the time), so
//! the admin, the services and the tests agree.

use crate::error::{ApiError, ApiResult};
use crate::items::Key;
use crate::time::epoch;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// How far ahead a change may be scheduled, in seconds (five years).
pub const MOST_AHEAD_SECS: i64 = 5 * 365 * 24 * 3600;

/// One saved version of an item: who made it, when, the whole row after the change, and the fields that changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Revision {
    pub id: i64,
    pub collection: String,
    pub item: Key,
    /// 1 for the first, one more for each change of the item.
    pub version: i32,
    /// `create` or `update`.
    pub action: String,
    pub user: Option<String>,
    /// UTC, `2026-11-29T10:00:00Z`.
    pub created_at: String,
    pub request_id: Option<String>,
    /// The row after the change.
    pub data: Value,
    /// The changed fields as they were before (an object; empty for the first version).
    pub before: Value,
    /// The changed fields as they are after.
    pub after: Value,
}

/// The fields that wait in a draft or a scheduled change, and which of them presets filled in (issue #1309): those nobody sent, so they
/// are worked out again when the change is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    /// Every field with its value (an object).
    pub fields: Value,
    /// The names of the fields that presets filled in.
    pub presets: Vec<String>,
}

/// The changes to an item that are saved but not live: the fields that differ from the item, kept until they are published or thrown away.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub collection: String,
    pub item: Key,
    /// Goes up with each save, and no draft ever has the version of another one: who publishes names the version they looked at.
    pub version: i64,
    pub data: Value,
    /// The fields of `data` that presets filled in at the last save ([`Kept`]); only the answer of that save shows them ([`SavedDraft`]).
    #[serde(default, skip_serializing)]
    pub presets: Vec<String>,
    /// The version of the draft that the last save was added to; None when there was none. Shown as `presets` is.
    #[serde(default, skip_serializing)]
    pub previous_version: Option<i64>,
    pub user: Option<String>,
    pub updated_at: String,
    /// Would a publish by the reader change fields that `data` leaves out, because they may not see them (issue #1884)? A field that only a preset
    /// of theirs fills in is one of them (issue #1957). It names none of them and not how many, and an answer says it only when it is so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// The answer of a save of a draft: the draft as it is now, with the fields that presets filled in at this save and the version it was added to, so
/// that who saved it can tell what they put in from what somebody else did (issues #1853, #1936).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SavedDraft {
    pub presets: Vec<String>,
    pub previous_version: Option<i64>,
    #[serde(flatten)]
    pub draft: Draft,
}

/// Why a publish is refused when the draft was saved again, or is gone, since the person looked at it.
pub const DRAFT_CHANGED: &str =
    "The draft was changed after you looked at it. Check the new draft, then publish it.";

/// Why a scheduled publish failed in the same case. It names no field and no value.
pub const DRAFT_CHANGED_SINCE_SET: &str = "The draft was changed after this was scheduled.";

/// Why a scheduled change is not made when another run has ended it, or somebody cancelled it, since it was taken up. Nobody is told: the change
/// has its end already.
pub const SCHEDULE_OVER: &str = "This scheduled change is over.";

impl Draft {
    /// Refused unless `seen`, the version somebody looked at, is the draft as it is now.
    pub fn is_as_seen(&self, seen: i64) -> ApiResult<()> {
        if self.version == seen {
            Ok(())
        } else {
            Err(ApiError::conflict(DRAFT_CHANGED))
        }
    }
}

/// What a scheduled change does when its time comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScheduleAction {
    /// Make the draft of the item live.
    Publish,
    /// Set the fields of `changes` (to unpublish: the status field set to its unpublished value).
    Change,
}

impl ScheduleAction {
    /// Every action a schedule may have; the API document lists these words (issue #1242).
    pub const ALL: [ScheduleAction; 2] = [ScheduleAction::Publish, ScheduleAction::Change];

    pub fn as_str(self) -> &'static str {
        match self {
            ScheduleAction::Publish => "publish",
            ScheduleAction::Change => "change",
        }
    }

    pub fn parse(text: &str) -> Option<ScheduleAction> {
        Self::ALL.into_iter().find(|a| a.as_str() == text)
    }
}

/// A change of an item that is set for a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    pub id: i64,
    pub collection: String,
    pub item: Key,
    pub run_at: String,
    /// `publish` or `change`.
    pub action: String,
    /// The fields a `change` sets (an object); empty for `publish`.
    pub changes: Value,
    /// The fields of `changes` that presets filled in ([`Kept`]); no answer shows them.
    #[serde(default, skip_serializing)]
    pub presets: Vec<String>,
    /// The version of the draft a `publish` is for; none for a `change`.
    #[serde(default)]
    pub draft_version: Option<i64>,
    pub user: Option<String>,
    pub created_at: String,
    /// `pending` until it is over: `done`, `failed` or `cancelled`.
    pub state: String,
    pub error: Option<String>,
    /// The fields that `error` speaks of ([`Failure`]), or, while the change waits, those that were deleted since it was set; no answer shows them.
    #[serde(default, skip_serializing)]
    pub error_fields: Vec<String>,
    /// How many runs have taken it up to make it ([`MOST_TRIES`]); no answer shows it.
    #[serde(default, skip_serializing)]
    pub tries: i32,
}

/// How many runs try to make a change that nothing refuses and that does not come to its end, because the server stops or the database is away
/// or has no time each time. The next run ends it as failed (issue #1856).
pub const MOST_TRIES: i32 = 10;

/// Why a change ended that was tried [`MOST_TRIES`] times. It names no field and no value.
pub const TRIED_TOO_OFTEN: &str =
    "This change was tried 10 times and could not be made. Look at the item, then set the change again.";

/// Why a scheduled change failed, in the words for the person who set it, and the fields those words speak of: somebody else is told the
/// reason only when they may read all of them (issue #1568), and one that names a row policy only when they may read the policies (issue #1639).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Failure {
    pub reason: String,
    pub fields: Vec<String>,
}

/// What is kept instead of the reason of a failed change when nobody can say any more who may read it: the fields it spoke of could not be
/// worked out, or one of them was deleted (issue #1641). It speaks of no field, so everybody who sees the schedule is told it.
pub const UNTOLD_REASON: &str =
    "This change could not be made, and the reason cannot be shown. You can set the change again.";

/// What a request to schedule a change says.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NewSchedule {
    /// When it happens: an ISO 8601 moment in UTC, ending with `Z` or `+00:00` (`2026-12-01T09:00:00Z`); another offset is refused.
    pub run_at: String,
    pub action: String,
    #[serde(default)]
    pub changes: Option<Value>,
    /// The version of the draft a `publish` makes live.
    #[serde(default)]
    pub draft_version: Option<i64>,
}

/// The request checked against the time now: the moment as seconds since 1970 (in the future, not more than five years ahead), the action, and the
/// fields of a `change` (a non-empty object that does not name `id`).
pub fn check_schedule(new: &NewSchedule, now: i64) -> ApiResult<(i64, ScheduleAction, Value)> {
    // The stamp reader also takes a bare `+00`; the document says `Z` or `+00:00` only.
    let utc = new.run_at.ends_with('Z') || new.run_at.ends_with("+00:00");
    let at = epoch(&new.run_at).filter(|_| utc).ok_or_else(|| {
        ApiError::field(
            "run_at",
            "Give a date and time in UTC, ending with Z or +00:00, such as 2026-12-01T09:00:00Z.",
        )
    })?;
    if at <= now {
        return Err(ApiError::field(
            "run_at",
            "The time has to be in the future.",
        ));
    }
    if at > now + MOST_AHEAD_SECS {
        return Err(ApiError::field(
            "run_at",
            "The time is too far ahead (five years at most).",
        ));
    }
    let action = ScheduleAction::parse(&new.action)
        .ok_or_else(|| ApiError::field("action", "The action is publish or change."))?;
    let changes = match (action, &new.changes) {
        (ScheduleAction::Publish, None) => Value::Object(Map::new()),
        (ScheduleAction::Publish, Some(_)) => {
            return Err(ApiError::field(
                "changes",
                "A publish has no changes: it makes the draft live.",
            ));
        }
        (ScheduleAction::Change, Some(Value::Object(o)))
            if !o.is_empty() && !o.contains_key("id") =>
        {
            Value::Object(o.clone())
        }
        (ScheduleAction::Change, _) => {
            return Err(ApiError::field(
                "changes",
                "A change names the fields to set, and not the id.",
            ));
        }
    };
    if action == ScheduleAction::Change && new.draft_version.is_some() {
        return Err(ApiError::field(
            "draft_version",
            "Only a publish is for a version of the draft.",
        ));
    }
    Ok((at, action, changes))
}

/// One field in the comparison of two versions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldDiff {
    pub field: String,
    pub left: Value,
    pub right: Value,
    pub changed: bool,
}

/// Two versions of an item side by side: every field of either, in the order of the left (then the fields only the right has), with whether they differ.
pub fn compare(left: &Value, right: &Value) -> Vec<FieldDiff> {
    let empty = Map::new();
    let (l, r) = (
        left.as_object().unwrap_or(&empty),
        right.as_object().unwrap_or(&empty),
    );
    let keys = l.keys().chain(r.keys().filter(|k| !l.contains_key(*k)));
    keys.map(|k| {
        let (a, b) = (
            l.get(k).cloned().unwrap_or(Value::Null),
            r.get(k).cloned().unwrap_or(Value::Null),
        );
        FieldDiff {
            field: k.clone(),
            changed: a != b,
            left: a,
            right: b,
        }
    })
    .collect()
}

/// The version to put back: the values a revision has for `own`, the fields of the collection as it is now that a person fills in (so not the key,
/// not a field Headla fills in itself, and not one that was deleted since), and, when `writable` is given, only the fields the caller may write.
pub fn restorable(data: &Value, own: &[String], writable: Option<&[String]>) -> Value {
    let kept = data
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| own.contains(k) && writable.is_none_or(|w| w.contains(k)));
    Value::Object(kept.map(|(k, v)| (k.clone(), v.clone())).collect())
}

#[cfg(test)]
#[path = "revisions_tests.rs"]
mod tests;
