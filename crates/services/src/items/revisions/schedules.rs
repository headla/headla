//! Scheduled changes (issue #26): a draft that goes live at a time, or fields that are set at a time (to unpublish an item: its status set to the
//! value that means unpublished). The person's grants are checked when the change is scheduled and again when it runs (`due`).

use super::drafts::{kept, only_readable};
use super::RevisionService;
use crate::items::write::refusal::names_a_policy;
use crate::shared::clock::now_secs;
use headla_access::{allowed_columns, visible};
use headla_core::items::revisions::{check_schedule, Kept, NewSchedule, Schedule, ScheduleAction};
use headla_core::*;

/// The most schedules one run takes (the job runs every minute, so the rest wait for the next).
pub const MOST_DUE: i64 = 50;

/// The schedule with only the changes to fields in `seen` (the columns the caller may read): a preset may have filled in others.
fn trimmed(s: Schedule, seen: &Collection) -> Schedule {
    Schedule {
        changes: only_readable(&s.changes, seen),
        ..s
    }
}

/// What a person is told of a failed change when the reason speaks of a field that they may not read, or names a row policy that is not theirs to
/// know.
const HIDDEN_REASON: &str =
    "This change could not be made, for a reason about a value that your role may not see. Ask an administrator.";

/// What somebody who lists the schedules of an item may know of the reason of a failed one.
struct Reader {
    /// Their key, when they are a signed-in person.
    user: Option<String>,
    /// The columns they may read (None: all of them).
    columns: Option<Vec<String>>,
    /// May they read the row policies, as the roles page shows them?
    policies: bool,
}

impl Reader {
    /// The schedule with the reason of its failure only when they may read every field the reason speaks of (issue #1568) and, when it names a
    /// row policy, they set the change or may read the policies (issue #1639). A change that waits has no reason, but it may keep the
    /// names of fields that were deleted meanwhile.
    fn told(&self, s: Schedule) -> Schedule {
        let columns = self.columns.as_deref();
        let unread = |f: &String| columns.is_some_and(|may| !may.contains(f));
        let knows_policies = self.policies || (self.user.is_some() && self.user == s.user);
        let hidden = s.error.as_deref().is_some_and(|reason| {
            s.error_fields.iter().any(unread) || (names_a_policy(reason) && !knows_policies)
        });
        if hidden {
            let error = Some(HIDDEN_REASON.into());
            return Schedule { error, ..s };
        }
        s
    }
}

impl RevisionService {
    /// Set a change of an item for a time; the answer shows the columns the caller may read.
    pub async fn schedule(
        &self,
        coll: &str,
        id: Key,
        new: &NewSchedule,
        caller: &Caller,
    ) -> ApiResult<Schedule> {
        let (a, c) = self.checked(coll, id, "update", caller).await?;
        let now = i64::try_from(now_secs()).unwrap_or(0);
        let (at, action, changes) = check_schedule(new, now)?;
        let changes = match action {
            ScheduleAction::Publish => {
                self.draft_as_seen(coll, id, new.draft_version).await?;
                Kept {
                    fields: changes,
                    presets: vec![],
                }
            }
            ScheduleAction::Change => kept(&a, &c, caller, &changes)?,
        };
        let user = Audit::new(caller, "update", coll, id.to_string()).user;
        let set = (at, action.as_str(), &changes, new.draft_version);
        let saved = self.repo.add_schedule(coll, id, set, user.as_deref());
        let seen = visible(&a.snap, &c, caller, "select");
        Ok(trimmed(saved.await?, &seen))
    }

    /// The draft a publish is set for is there, and `seen`, the version the person looked at, is the draft as it is now.
    async fn draft_as_seen(&self, coll: &str, id: Key, seen: Option<i64>) -> ApiResult<()> {
        let draft =
            self.repo.draft(coll, id).await?.ok_or_else(|| {
                ApiError::conflict("There is no draft to publish: save one first.")
            })?;
        let seen = seen.ok_or_else(|| {
            ApiError::field(
                "draft_version",
                "Name the version of the draft to publish: the draft says it as version.",
            )
        })?;
        draft.is_as_seen(seen)
    }

    /// The schedules of an item, with the columns the caller may read: those still to happen first. The reason of one
    /// that failed was written for the person who set it, so anybody else gets it only as far as [`Reader::told`] says.
    pub async fn schedules(
        &self,
        coll: &str,
        id: Key,
        caller: &Caller,
    ) -> ApiResult<Vec<Schedule>> {
        let (a, c) = self.reading(coll, id, caller).await?;
        let seen = visible(&a.snap, &c, caller, "select");
        let reader = Reader {
            user: caller.user.clone(),
            columns: allowed_columns(&a.snap, caller, coll, "select"),
            policies: a.can(caller, "headla:roles", "select"),
        };
        let shown = |s| reader.told(trimmed(s, &seen));
        let found = self.repo.schedules(coll, id).await?;
        Ok(found.into_iter().map(shown).collect())
    }

    /// Cancel a schedule that has not run (404 when it is not there or has run).
    pub async fn cancel_schedule(
        &self,
        coll: &str,
        id: Key,
        schedule: i64,
        caller: &Caller,
    ) -> ApiResult<()> {
        self.checked(coll, id, "update", caller).await?;
        if self.repo.cancel_schedule(coll, id, schedule).await? {
            Ok(())
        } else {
            Err(ApiError::not_found(
                "Schedule not found, or it has already run.",
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The closest test is `a_scheduled_change_with_a_hidden_value_that_is_refused_names_it_in_the_log_only` in `crates/server/tests`, whose
    /// change has failed. Its change is over, and this one waits, so it asks [`Reader::told`] itself (issue #1641).
    #[test]
    fn a_change_that_waits_is_not_told_as_failed_when_a_field_goes() {
        let change = |state: &str, error: Option<&str>| -> Schedule {
            let row = json!({"id": 1, "collection": "articles", "item": 1, "run_at": "", "action": "change", "changes": {}, "user": null, "created_at": "",
                "state": state, "error": error, "error_fields": ["title"]});
            serde_json::from_value(row).unwrap()
        };
        let said = |s: Schedule, columns: Option<&[&str]>| {
            let columns = columns.map(|may| may.iter().map(|c| c.to_string()).collect());
            let reader = Reader {
                user: None,
                columns,
                policies: false,
            };
            reader.told(s).error
        };
        let may = Some(&["note"][..]);
        assert_eq!(said(change("pending", None), may), None);
        let failed = || change("failed", Some("About title."));
        assert_eq!(said(failed(), may).as_deref(), Some(HIDDEN_REASON));
        assert_eq!(said(failed(), None).as_deref(), Some("About title."));
        // A visitor is not the person who set a change that nobody is known to have set (issue #1639).
        let ruled = "Not allowed by the row policies of your role: \"own\".";
        let ruled = said(change("failed", Some(ruled)), None);
        assert_eq!(ruled.as_deref(), Some(HIDDEN_REASON));
    }
}
