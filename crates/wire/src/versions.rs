//! The shapes of the versions of an item (issue #26): a revision, a draft and a scheduled change, as `GET /items/{collection}/{id}/revisions`,
//! `/draft` and `/schedules` show them, and the body that sets a change for a time.

use serde::Serialize;
use serde_json::Value;

/// One saved version of an item.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Revision {
    pub id: i64,
    /// 1 for the first, one more for each change.
    pub version: i64,
    /// `create` or `update`.
    pub action: String,
    /// The id of the person who made it (`token:…` for an API token).
    pub user: Option<String>,
    /// UTC, `2026-11-29T10:00:00Z`.
    pub created_at: String,
    /// The row after the change (the columns the reader may read).
    pub data: Value,
    /// The changed fields before and after.
    pub before: Value,
    pub after: Value,
}

crate::json_read!(Revision {
    id,
    version,
    action,
    user: default,
    created_at,
    data: default,
    before: default,
    after: default
});

/// The changes to an item that are saved and not live.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Draft {
    /// Goes up with each save; a publish names the version that was looked at.
    pub version: i64,
    pub data: Value,
    pub user: Option<String>,
    pub updated_at: String,
    /// A publish by the reader also changes fields that are not in `data`, because they may not see them; left out when it changes none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

crate::json_read!(Draft {
    version,
    data: default,
    user: default,
    updated_at,
    hidden: default
});

/// The answer of a save of the draft: the draft as it is now, and what this save put into it beside the fields that were sent.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SavedDraft {
    #[serde(flatten)]
    pub draft: Draft,
    /// The fields that the presets of the person who saved filled in now. A field that somebody sent before is not among them.
    pub presets: Vec<String>,
    /// The version of the draft that the fields were added to; None when there was none.
    pub previous_version: Option<i64>,
}

crate::json_read!(SavedDraft {
    draft: flatten,
    presets: default,
    previous_version
});

/// What is sent to make a draft live.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Publish {
    /// The `version` of the draft that was looked at. When the draft has changed since, nothing is written.
    pub version: i64,
}

crate::json_read!(Publish { version });

/// A change of an item set for a time.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Schedule {
    pub id: i64,
    pub run_at: String,
    /// `publish` or `change`.
    pub action: String,
    pub changes: Value,
    /// The version of the draft a `publish` is for.
    pub draft_version: Option<i64>,
    pub user: Option<String>,
    /// `pending` until it is over: `done`, `failed` or `cancelled`.
    pub state: String,
    pub error: Option<String>,
}

crate::json_read!(Schedule {
    id,
    run_at,
    action,
    changes: default,
    draft_version: default,
    user: default,
    state,
    error: default
});

/// What is sent to set a change for a time.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewSchedule {
    /// When it happens: a moment in UTC (it ends with `Z` or `+00:00`), in the future and at most five years ahead.
    #[cfg_attr(
        feature = "openapi",
        schema(format = DateTime, pattern = r"(Z|\+00:00)$")
    )]
    pub run_at: String,
    /// One of the actions the server knows (the document lists them).
    pub action: String,
    /// The fields a `change` sets, by name and without the id; left out for a `publish`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<Value>,
    /// The `version` of the draft a `publish` is for, which it needs; left out for a `change`. When the draft has changed by then, the publish
    /// ends as failed and writes nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_version: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What the server answered, recorded.
    const REVISION: &str = r#"{"id":9,"version":3,"action":"update","user":"3f2a","created_at":"2026-11-29T10:00:00Z","data":{"id":2,"title":"New"},"before":{"title":"Old"},"after":{"title":"New"}}"#;
    const DRAFT: &str = r#"{"version":7,"data":{"title":"Soon"},"user":"3f2a","updated_at":"2026-11-29T10:05:00Z"}"#;
    const SAVED: &str = r#"{"version":7,"data":{"title":"Soon"},"user":"3f2a","updated_at":"2026-11-29T10:05:00Z","presets":["status"],"previous_version":6}"#;
    const SCHEDULE: &str = r#"{"id":4,"run_at":"2030-06-01T09:00:00Z","action":"change","changes":{"status":"archived"},"draft_version":null,"user":"3f2a","state":"pending","error":null}"#;

    #[test]
    fn a_revision_a_draft_and_a_schedule_are_read_as_recorded_and_written_the_same() {
        let r: Revision = serde_json::from_str(REVISION).unwrap();
        assert_eq!((r.version, r.after["title"].clone()), (3, json!("New")));
        assert_eq!(serde_json::to_string(&r).unwrap(), REVISION);
        let d: Draft = serde_json::from_str(DRAFT).unwrap();
        assert_eq!(serde_json::to_string(&d).unwrap(), DRAFT);
        // Issue #1884: said only of a draft that holds more than is shown.
        let more = r#"{"version":7,"data":{},"user":null,"updated_at":"2026-11-29T10:05:00Z","hidden":true}"#;
        let more_read: Draft = serde_json::from_str(more).unwrap();
        assert_eq!((d.hidden, more_read.hidden), (false, true));
        assert_eq!(serde_json::to_string(&more_read).unwrap(), more);
        let saved: SavedDraft = serde_json::from_str(SAVED).unwrap();
        assert_eq!(
            (&saved.draft, &saved.presets[..]),
            (&d, &["status".to_string()][..])
        );
        assert_eq!(saved.previous_version, Some(6));
        assert_eq!(serde_json::to_string(&saved).unwrap(), SAVED);
        let s: Schedule = serde_json::from_str(SCHEDULE).unwrap();
        assert_eq!((s.state.as_str(), s.error.clone()), ("pending", None));
        assert_eq!(serde_json::to_string(&s).unwrap(), SCHEDULE);
    }

    #[test]
    fn a_request_to_schedule_sends_changes_only_when_there_are_some() {
        let publish = NewSchedule {
            run_at: "2030-06-01T09:00:00Z".into(),
            action: "publish".into(),
            changes: None,
            draft_version: Some(7),
        };
        assert_eq!(
            serde_json::to_string(&publish).unwrap(),
            r#"{"run_at":"2030-06-01T09:00:00Z","action":"publish","draft_version":7}"#
        );
        let change = NewSchedule {
            changes: Some(json!({"status": "x"})),
            action: "change".into(),
            draft_version: None,
            ..publish
        };
        let change = serde_json::to_string(&change).unwrap();
        assert!(change.ends_with(r#""changes":{"status":"x"}}"#), "{change}");
    }
}
