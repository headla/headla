//! Repeating jobs on a cron schedule. Every instance ticks, and every instance
//! tries to queue the job for each tick with the tick's time as the idempotency
//! key; the queue stores the first and drops the rest, so a repeating job runs
//! once per tick however many instances run.

use crate::guard::survive;
use crate::job::Job;
use crate::queue::{Queue, QueueError, Queued};
use apalis_cron::CronScheduler;
use futures::future::BoxFuture;
use futures::stream::BoxStream;
use futures::StreamExt;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// A schedule could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScheduleError {
    #[error("\"{0}\" is not a cron expression: {1}")]
    BadCron(String, String),
}

type Enqueue =
    Arc<dyn Fn(Queue, String) -> BoxFuture<'static, Result<Queued, QueueError>> + Send + Sync>;

/// A job that repeats.
#[derive(Clone)]
pub struct Schedule {
    name: String,
    cron: cron::Schedule,
    enqueue: Enqueue,
    /// Ticks given by the caller instead of the cron expression on the wall clock.
    ticks: Option<watch::Receiver<u64>>,
}

impl std::fmt::Debug for Schedule {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Schedule").finish_non_exhaustive()
    }
}

/// A cron expression with six fields (seconds first, as the `cron` crate reads
/// them); the usual five (minute first) are accepted too and run at second 0.
pub fn parse_cron(expr: &str) -> Result<cron::Schedule, ScheduleError> {
    let expr = expr.trim();
    let full = if expr.split_whitespace().count() == 5 {
        format!("0 {expr}")
    } else {
        expr.to_string()
    };
    cron::Schedule::from_str(&full)
        .map_err(|e| ScheduleError::BadCron(expr.to_string(), e.to_string()))
}

impl Schedule {
    /// Queue `make()` on every tick of `cron`. `name` identifies the schedule
    /// across instances, so give each schedule its own.
    pub fn new<J, F>(name: &str, cron: &str, make: F) -> Result<Schedule, ScheduleError>
    where
        J: Job,
        F: Fn() -> J + Send + Sync + 'static,
    {
        let make = Arc::new(make);
        let enqueue: Enqueue = Arc::new(move |queue: Queue, key: String| {
            let job = make();
            Box::pin(async move { queue.enqueue_once(&job, &key, Duration::ZERO).await })
        });
        Ok(Schedule {
            name: name.to_string(),
            cron: parse_cron(cron)?,
            enqueue,
            ticks: None,
        })
    }

    /// Tick whenever `clock` moves, at the second it moves to, instead of on the cron expression
    /// with the wall clock. Tests drive a schedule this way, so what they see never depends on
    /// how fast the machine is (issue #558). A move the ticker has not seen yet when the clock
    /// moves again is skipped, as a wall-clock tick is missed on a busy machine.
    pub fn with_ticks(mut self, clock: watch::Receiver<u64>) -> Schedule {
        self.ticks = Some(clock);
        self
    }

    /// The seconds this schedule ticks at: its clock when it has one, else the cron expression.
    fn tick_stream(&self) -> BoxStream<'static, Result<u64, String>> {
        match self.ticks.clone() {
            Some(clock) => futures::stream::unfold(clock, |mut clock| async move {
                clock.changed().await.ok()?;
                let at = *clock.borrow_and_update();
                Some((Ok(at), clock))
            })
            .boxed(),
            None => wall_clock(self.cron.clone()),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The idempotency key of the tick at `timestamp` (seconds).
    pub fn key(&self, timestamp: u64) -> String {
        format!("{}@{timestamp}", self.name)
    }

    /// Queue the job of the tick at `timestamp`.
    pub async fn fire(&self, queue: &Queue, timestamp: u64) -> Result<Queued, QueueError> {
        (self.enqueue)(queue.clone(), self.key(timestamp)).await
    }
}

/// The ticks of `cron` on the wall clock. A tick that has already passed when it is asked for (the computer slept, the queue answered
/// slowly) is reported once. `CronScheduler` keeps such a tick as its next one and would report it without an end, so a new one takes
/// its place and goes on from the present time.
fn wall_clock(cron: cron::Schedule) -> BoxStream<'static, Result<u64, String>> {
    let ticks = |cron: &cron::Schedule| CronScheduler::new(cron.clone()).into_stream().boxed();
    let first = ticks(&cron);
    futures::stream::unfold((cron, first), move |(cron, mut now)| async move {
        let tick = now.next().await?;
        if tick.is_err() {
            now = ticks(&cron);
        }
        let tick = tick.map(|t| t.get_timestamp()).map_err(|e| e.to_string());
        Some((tick, (cron, now)))
    })
    .boxed()
}

/// Keep ticking until told to stop; queue the job at each tick.
pub fn run(queue: Queue, schedule: Schedule, mut stopped: watch::Receiver<bool>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = schedule.tick_stream();
        loop {
            tokio::select! {
                changed = stopped.changed() => {
                    // The sender went away or said stop.
                    if changed.is_err() || *stopped.borrow() {
                        return;
                    }
                }
                tick = ticks.next() => match tick {
                    Some(Ok(at)) => {
                        match survive(schedule.name(), schedule.fire(&queue, at)).await {
                            Some(Ok(Queued::New)) => tracing::debug!(schedule = schedule.name(), at, "queued"),
                            Some(Ok(Queued::Duplicate)) => tracing::debug!(schedule = schedule.name(), at, "another instance queued it"),
                            Some(Err(e)) => tracing::error!(schedule = schedule.name(), error = %e, "could not queue"),
                            None => {}
                        }
                    }
                    Some(Err(e)) => tracing::warn!(schedule = schedule.name(), error = %e, "a tick was missed"),
                    None => return,
                },
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_and_six_field_expressions_are_read() {
        assert!(
            parse_cron("*/5 * * * *").is_ok(),
            "five fields: minute first"
        );
        assert!(
            parse_cron("0 */5 * * * *").is_ok(),
            "six fields: seconds first"
        );
        assert!(parse_cron("1/1 * * * * *").is_ok());
        let five = parse_cron("30 2 * * *").map(|s| s.to_string());
        let six = parse_cron("0 30 2 * * *").map(|s| s.to_string());
        assert_eq!(five, six, "five fields run at second 0");
    }

    #[test]
    fn a_tick_has_one_key_whoever_asks() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Beat;
        impl Job for Beat {
            const NAME: &'static str = "test.beat";
        }
        let a = Schedule::new("beat", "* * * * *", || Beat).map(|s| s.key(1_700_000_000));
        let b = Schedule::new("beat", "* * * * *", || Beat).map(|s| s.key(1_700_000_000));
        assert_eq!(a.as_deref(), Ok("beat@1700000000"));
        assert_eq!(a, b);
    }

    // New test: the closest one, `a_tick_has_one_key_whoever_asks`, is synchronous and never
    // ticks; the integration test in tests/schedule.rs drives a given clock, so neither reaches
    // the wall-clock branch of `tick_stream` (review of #558).
    #[tokio::test]
    async fn without_a_clock_the_cron_expression_ticks_at_the_current_second() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Beat;
        impl Job for Beat {
            const NAME: &'static str = "test.beat";
        }
        let now = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default()
        };
        let schedule = Schedule::new("beat", "* * * * * *", || Beat).map_err(|e| e.to_string());
        let mut ticks = schedule.as_ref().map(Schedule::tick_stream).ok();
        let before = now();
        // An every-second expression ticks within a second; the limit only stops a hang.
        let tick = match ticks.as_mut() {
            Some(t) => tokio::time::timeout(Duration::from_secs(30), t.next()).await,
            None => panic!("schedule not made: {schedule:?}"),
        };
        let after = now();
        let at = match tick {
            Ok(Some(Ok(at))) => at,
            other => panic!("no tick from the cron expression: {other:?}"),
        };
        assert!(
            (before..=after + 1).contains(&at),
            "tick at {at} is not the current second ({before}..={after})"
        );
    }

    // Closest test: `without_a_clock_the_cron_expression_ticks_at_the_current_second`, which asks for one tick and is never late.
    #[tokio::test]
    async fn a_late_tick_is_reported_once_and_the_schedule_goes_on() {
        let mut ticks = wall_clock(parse_cron("* * * * * *").unwrap());
        assert!(matches!(ticks.next().await, Some(Ok(_))));
        // The next tick is known now; it passes while nobody asks for it.
        tokio::time::sleep(Duration::from_millis(2_100)).await;
        assert!(matches!(ticks.next().await, Some(Err(_))), "the late tick");
        let next = tokio::time::timeout(Duration::from_secs(30), ticks.next()).await;
        assert!(matches!(next, Ok(Some(Ok(_)))), "{next:?}");
    }

    #[test]
    fn a_bad_expression_says_which() {
        let e = parse_cron("every day").err();
        assert!(matches!(e, Some(ScheduleError::BadCron(ref x, _)) if x == "every day"));
        assert!(parse_cron("").is_err());
        assert!(parse_cron("61 * * * *").is_err());
    }
}
