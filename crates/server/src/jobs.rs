//! Background jobs in the binary: the queue of this project, the jobs Headla
//! itself runs and the workers that run them. `headla` runs workers beside the
//! web server by default; `headla worker` runs only them, and `--no-workers`
//! runs only the web server, so each can be scaled alone.

use crate::Started;
use headla_core::queue_name;
use headla_jobs::{start, Job, JobError, Queue, Registry, Relay, RunConfig, Schedule, Workers};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Days a finished job is kept in the list before the clean-up forgets it.
pub const KEEP_DONE_DAYS: u32 = 7;

/// Forget jobs that finished more than `days` days ago (failed ones stay, so
/// there is always something to look at and retry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanUpJobs {
    pub days: u32,
}

impl Job for CleanUpJobs {
    const NAME: &'static str = "jobs.cleanup";
    const MAX_ATTEMPTS: u32 = 3;
}

/// Days an entry of the activity list is kept when `HEADLA_ACTIVITY_RETENTION_DAYS` is not set.
pub const KEEP_ACTIVITY_DAYS: u32 = 365;

/// The days the activity list is kept: `HEADLA_ACTIVITY_RETENTION_DAYS`, 365 when it is not set,
/// 0 for ever (no retention job runs). A value that is not a whole number counts as not set.
pub fn activity_days(value: Option<&str>) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(KEEP_ACTIVITY_DAYS)
}

/// Remove the entries of the activity list older than `days` days (the retention of the log; the
/// only way the append-only list ever loses an entry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgetActivity {
    pub days: u32,
}

impl Job for ForgetActivity {
    const NAME: &'static str = "activity.retention";
    const MAX_ATTEMPTS: u32 = 3;
}

/// Versions of each item kept when `HEADLA_REVISIONS_KEEP` is not set.
pub const KEEP_REVISIONS: u32 = 50;

/// The versions kept of each item: `HEADLA_REVISIONS_KEEP`, 50 when it is not set, 0 for all of them (no clean-up job runs). A value that is not a
/// whole number counts as not set.
pub fn revisions_keep(value: Option<&str>) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(KEEP_REVISIONS)
}

/// Make the scheduled changes of items that are due (issue #26). Runs every minute; each change runs once, as the person who set it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishDue;

impl Job for PublishDue {
    const NAME: &'static str = "items.publish_due";
    const MAX_ATTEMPTS: u32 = 3;
}

/// Forget the versions of items beyond the newest `keep` of each.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PruneRevisions {
    pub keep: u32,
}

impl Job for PruneRevisions {
    const NAME: &'static str = "items.prune_revisions";
    const MAX_ATTEMPTS: u32 = 3;
}

/// The queue of the project in `db`.
pub fn queue_of(db: &headla_db::Db) -> Queue {
    Queue::new(db.queue_pool(), queue_name(db.pg_schema.as_deref()))
}

/// This project's queue.
pub fn queue(started: &Started) -> Queue {
    queue_of(&started.db)
}

/// The handlers of the jobs of the items: the scheduled changes that are due, and the clean-up of old versions.
fn with_item_jobs(own: Registry, started: &Started) -> Registry {
    let (due, pruning) = (started.services.clone(), started.services.clone());
    own.on::<PublishDue, _, _>(move |_, _| {
        let services = due.clone();
        async move {
            let ran = services
                .revisions
                .run_due()
                .await
                .map_err(JobError::retry)?;
            if ran > 0 {
                tracing::info!(ran, "scheduled changes made");
            }
            Ok(())
        }
    })
    .on::<PruneRevisions, _, _>(move |job, _| {
        let services = pruning.clone();
        async move {
            let n = services
                .revisions
                .prune(job.keep)
                .await
                .map_err(JobError::retry)?;
            tracing::info!(forgotten = n, "old versions of items forgotten");
            Ok(())
        }
    })
}

/// The handlers of the jobs Headla runs itself.
pub fn registry(started: &Started) -> Registry {
    let repos = started.repos.clone();
    let own = Registry::new().on::<CleanUpJobs, _, _>(move |job, _| {
        let repos = repos.clone();
        async move {
            let n = repos
                .jobs
                .clean_up(job.days)
                .await
                .map_err(JobError::retry)?;
            tracing::info!(forgotten = n, "cleaned up finished jobs");
            Ok(())
        }
    });
    let repos = started.repos.clone();
    let export = headla_db::PgExport {
        db: started.db.clone(),
    };
    let sinks = started.log_export.names();
    let own = own.on::<ForgetActivity, _, _>(move |job, _| {
        let (repos, export, sinks) = (repos.clone(), export.clone(), sinks.clone());
        async move {
            // While a sink of the log export is on, an entry stays until every sink has it.
            let exported_to = if sinks.is_empty() {
                None
            } else {
                Some(export.exported_to(&sinks).await.map_err(JobError::retry)?)
            };
            let n = repos
                .activity
                .forget_older_than(job.days, exported_to)
                .await
                .map_err(JobError::retry)?;
            // A removal of audit entries is itself a logged event.
            tracing::warn!(target: "headla::security", event = "activity_retention", "event=activity_retention days={} removed={n}", job.days);
            Ok(())
        }
    });
    let own = with_item_jobs(own, started);
    let own = headla_services::files::sweep::register(&started.services, own);
    // Email: the `mail.send` job; webhooks: the dispatch and the delivery.
    let own = started.mailer.register(own);
    started
        .services
        .webhooks
        .deliverer()
        .register(own, queue(started))
}

/// The repeating jobs Headla runs itself: a clean-up of finished jobs every night at 03:30 UTC, the
/// retention of the activity list at 03:45 (unless it is kept for ever), the versions of items at 04:15
/// (unless all are kept), the sweep of bytes no file holds at 04:30 and, every minute, the scheduled changes of items that are due.
pub fn schedules() -> Vec<Schedule> {
    let days = activity_days(crate::config::activity_retention_days().as_deref());
    let cleanup = Schedule::new("jobs.cleanup", "30 3 * * *", || CleanUpJobs {
        days: KEEP_DONE_DAYS,
    });
    let retention = (days > 0)
        .then(|| {
            Schedule::new("activity.retention", "45 3 * * *", move || ForgetActivity {
                days,
            })
        })
        .and_then(Result::ok);
    let keep = revisions_keep(crate::config::revisions_keep().as_deref());
    let prune = (keep > 0)
        .then(|| {
            Schedule::new("items.prune_revisions", "15 4 * * *", move || {
                PruneRevisions { keep }
            })
        })
        .and_then(Result::ok);
    let due = Schedule::new("items.publish_due", "* * * * *", || PublishDue).ok();
    cleanup
        .into_iter()
        .chain(retention)
        .chain(prune)
        .chain(due)
        .chain(headla_services::files::sweep::schedule())
        .collect()
}

/// Start the workers and tickers of the built-in jobs.
pub fn run(started: &Started) -> Workers {
    run_with(
        started,
        registry(started),
        schedules(),
        &RunConfig::default(),
    )
}

/// Start workers for `registry` and tick `schedules` (the self-test adds jobs of its own). The
/// workers also relay the transactional outbox to the queue, so a message or a job written with
/// a change reaches the queue even when the process that wrote it stopped right after.
pub fn run_with(
    started: &Started,
    registry: Registry,
    schedules: Vec<Schedule>,
    cfg: &RunConfig,
) -> Workers {
    let mut workers = start(&queue(started), Arc::new(registry), schedules, cfg);
    let relay = Relay::new(
        started.repos.outbox.clone(),
        headla_services::automations::rules(),
    );
    workers.relay(relay, cfg.poll);
    workers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_activity_list_is_kept_a_year_unless_the_operator_says_otherwise() {
        assert_eq!(activity_days(None), 365);
        assert_eq!(activity_days(Some("")), 365);
        assert_eq!(
            activity_days(Some("many")),
            365,
            "not a number counts as not set"
        );
        assert_eq!(activity_days(Some(" 90 ")), 90);
        assert_eq!(activity_days(Some("0")), 0, "0 keeps it for ever");
        assert_eq!(ForgetActivity::NAME, "activity.retention");
    }

    #[test]
    fn fifty_versions_of_each_item_are_kept_unless_the_operator_says_otherwise() {
        assert_eq!(revisions_keep(None), 50);
        assert_eq!(revisions_keep(Some("lots")), 50);
        assert_eq!(revisions_keep(Some(" 10 ")), 10);
        assert_eq!(revisions_keep(Some("0")), 0, "0 keeps all of them");
    }

    #[test]
    fn the_scheduled_changes_are_looked_at_every_minute_and_the_clean_up_can_be_off() {
        let names: Vec<String> = schedules().iter().map(|s| s.name().to_string()).collect();
        assert!(
            names.contains(&"items.publish_due".to_string()),
            "{names:?}"
        );
        assert_eq!(PublishDue::NAME, "items.publish_due");
        assert_eq!(PruneRevisions::NAME, "items.prune_revisions");
        assert!(
            names.contains(&"files.sweep".to_string()),
            "bytes no file holds are swept every night: {names:?}"
        );
    }
}
