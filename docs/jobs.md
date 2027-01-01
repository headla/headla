# Background jobs and events

Slow or retryable work (webhooks, emails, imports, image processing, scheduled
publishing) does not run inside an API request. It is a **job**: a row in
PostgreSQL that a worker takes, runs and marks done or failed. Jobs are queued by
`headla-jobs` on the [`apalis`](https://crates.io/crates/apalis) queue library
(MIT, with its PostgreSQL backend, `FOR UPDATE SKIP LOCKED`), so no extra service is needed.

## A job

A job is a struct with a name and a version, stored as JSON:

```rust
#[derive(Serialize, Deserialize)]
struct SendWebhook { url: String, event: String }

impl Job for SendWebhook {
    const NAME: &'static str = "webhook.send";   // never rename: queued jobs carry it
    const VERSION: u32 = 1;                      // raise when old payloads can't be read as the new struct
    const MAX_ATTEMPTS: u32 = 5;                 // runs in all, the first one included
}
```

A handler owns what it needs by capturing it, and is registered by type:

```rust
let registry = Registry::new().on::<SendWebhook, _, _>(move |job, ctx| {
    let client = client.clone();
    async move {
        client.post(&job.url).await.map_err(JobError::retry)?;   // may pass: run again after a wait
        Ok(())
    }
});
```

- `JobError::Retry` runs the job again after an exponentially growing wait with jitter (5 s, 10 s,
  20 s … at most 5 minutes; each wait is a random time between half of that and all of it) until `MAX_ATTEMPTS` runs are used up.
- `JobError::Fatal` (and a payload that can't be read, or a name with no handler) does not retry.
- A job that is out of attempts stays in the **failed list** (the Jobs page, state
  *failed*), with its error and payload. Nothing is dropped. **Retry** there gives it all its
  runs again.
- A worker never runs a version newer than its own: that job is retried until a newer worker
  takes it (during a rolling update). An older version is read with the struct's serde defaults.
- **A handler that panics** is a failed run like any other (OWASP ASVS 5.0.0 V16.5.4): the runner
  catches the panic, logs it with the job's name and id, and returns `JobError::Retry` with the
  panic's message ("`mail.send` panicked: …"). The job is retried by the same policy, ends in the
  failed list with that message when its runs are used up, and the worker takes the next job. The
  queue library alone does not do this: a panic ends the worker's future, and the job is neither
  retried nor marked failed. The loops that run beside the workers (the outbox relay, the schedule
  tickers, the event rules) log a panic in one pass and carry on.

Queue a job with `Queue::enqueue(&job)`, `enqueue_in(&job, delay)` for later, or
`enqueue_once(&job, key, delay)`, which queues one job per `key` however many instances ask.

## Repeating jobs

`Schedule::new("name", "30 3 * * *", || Job { .. })` queues a job on a cron schedule (five
fields, or six with seconds first). Every instance ticks and tries to queue the job for each
tick with the tick's time as the idempotency key; the queue stores the first and drops the rest,
so a repeating job runs **once per tick** however many instances run. Headla runs five itself:
`jobs.cleanup` at 03:30 UTC forgets jobs that finished more than 7 days ago (failed ones stay). `items.publish_due` runs every minute and makes the scheduled changes of items that are due, those from a time when no server ran too; one that a stop interrupted has changed nothing and is tried again at the next run ([revisions.md](revisions.md#after-a-stop-or-an-error)); `items.prune_revisions` at 04:15 UTC forgets the versions of items beyond `HEADLA_REVISIONS_KEEP` (default 50, `0` keeps all). `files.sweep` at 04:30 UTC forgets the bytes that no file holds any more, older than an hour ([files.md](files.md)). `activity.retention` at 03:45 UTC forgets entries of the activity list older than `HEADLA_ACTIVITY_RETENTION_DAYS` (default 365, `0` keeps all); while the log export is on, an entry stays until every sink has it.

## Running workers

- `headla` (serve) runs workers in the same process, up to 4 jobs at a time ([limits.md](limits.md#for-the-whole-server)
  has the other limits).
- `headla --no-workers` (or `HEADLA_WORKERS=0`) serves only.
- `headla worker` runs only workers, with no web server. Start as many as the load needs.

All of them share the queue of the project (one queue per PostgreSQL schema, so projects in one
database never run each other's jobs). Stopping (Ctrl+C or SIGTERM) is graceful: the web server finishes its open
requests first, because they can still queue jobs; then a worker takes no new
job, running jobs get up to 30 seconds to finish, and anything unfinished is handed back to the
queue: `Workers::stop` sets the jobs the worker took (fetched ahead of running, or dropped at the end of the
grace period) back to pending once the worker has ended, so another worker takes them at once and not after
the orphan window of the library (a worker that dies is noticed by its missing heartbeat and its jobs return
after that window). The `apalis` tables are shared by every project, so the migration does not touch them when
they exist: a project that starts beside running workers cannot deadlock with them.

When PostgreSQL cannot be reached for a moment, a worker ends with "job worker stopped with an error" in the log. It starts again by
itself once the database answers: after 1 second at first, and after up to 30 seconds while the fault stays. The jobs it had taken go
back to the queue first.

## Jobs written with a change: the outbox

A job that a change causes must exist if and only if the change was committed. Queuing it after the
commit loses it when the process stops in between, and queuing it before leaves a job for a change
that was rolled back. So a service does not call the queue: it adds the job to the **audit entry**
of the change (`Audit::queue`, `Audit::store_link`, `Audit::announce`), and the repository writes it
to the `headla_outbox` table in the transaction that commits the change (`tx::commit`; the
transactional outbox pattern, [microservices.io](https://microservices.io/patterns/data/transactional-outbox.html)).
A rolled-back change leaves no row.

A **relay** (`headla_jobs::Relay`, run by every worker with the poll interval) moves the rows to the
queue: in one transaction it inserts the job into the queue table and removes the row, so a row is
there until its job is, and a row that is moved twice (a relay that stopped in between, or two
relays) queues one job, because the job's idempotency key is `outbox:` plus the row's id. Delivery is
**at least once**; if the queue cannot be written the rows stay and the next pass tries again.
Several relays can run: they take different rows (`FOR UPDATE SKIP LOCKED`).

| Written with | Rows |
|---|---|
| the invite, the resent invite, the reset request, the email-change request | the link and the `mail.send` job(s) |
| the password change or reset, the email change | the notice `mail.send` job |
| an event named in `Context::start_jobs_on` | an event row that the relay turns into the jobs of its `Rules` |
| a sign-in from a new browser | the device row and the `mail.send` job of the new-sign-in notice |

A message that has no change with it (the test email) is added with `Outbox::queue`, in a transaction
of its own.

## Idempotent handlers

Delivery is at least once, so a handler can run twice for one message (a worker stopped after the
work was done and before the job was marked done). A handler that must not repeat its effect
records the message's id with `Processed` (`headla_processed_messages`, one row per consumer and
id; the idempotent consumer pattern,
[microservices.io](https://microservices.io/patterns/communication-style/idempotent-consumer.html))
and skips an id it has seen. The id is marked *before* the effect (`Processed::begin`: fresh, done, in
flight, or an old mark of a run that stopped) and recorded after it, which makes the window of a worker that
stops in between visible. `mail.send` does ([email.md](email.md), "A worker that stops after the send").

## Events

Services say what happened **after the commit**; they never do slow side effects themselves.
`headla-events` is an in-process bus (a broadcast channel): `publish` never waits and never fails.
It is for work that may be lost: it does not survive a restart and a subscriber that is slow misses
events. An event that **starts a job** must not use it: name the event in
`Context::start_jobs_on` and the change writes the event to the outbox with itself (above); the
relay turns it into the jobs of the `Rules` it was given. `Workers::listen` (bus to jobs) stays for
work that may be lost.

The events are listed by the domains that publish them (`core/src/<domain>/events.rs`) and written out in
[reference/events.md](reference/events.md).

| Event | Data | Published by |
|---|---|---|
| `item.created`, `item.updated`, `item.deleted` | `collection`, `id` | `ItemService` |
| `user.created`, `user.updated`, `user.deleted` | `id` | `UserService` |

Each event also carries the user and the request reference. A subscriber that has slow work
queues a job and returns, with `Rules`:

```rust
let rules = Rules::new().on(names::ITEM_CREATED, |e: &Event| {
    Some(SendWebhook { url: "…".into(), event: e.name.clone() })
});
workers.listen(&queue, &services.ctx.events, rules);   // from the bus: may be lost
workers.relay(Relay::new(repos.outbox.clone(), rules), poll);   // from the outbox: never lost
```

The bus lives in one process; the job it queues is stored and runs on any instance.

## Webhooks

Webhooks ([webhooks.md](webhooks.md)) use this: every item event is written to the outbox, the relay queues `webhooks.dispatch`, which
queues one `webhooks.deliver` for each webhook that listens (six runs, with the back-off above). A delivery that is out of runs stays
in the failed list under its name.

## The Jobs page and API

**Jobs** (superusers only; other roles need grants on `headla:jobs`) lists jobs as *queued*,
*running*, *done*, *failed* or *cancelled*, filtered by state and name, with counts. The
details panel shows the payload, the error and the runs. **Retry** (a failed or cancelled job)
and **Cancel** (a queued job that has not started) work from the table or the bulk bar, and are
logged in the activity list. The page Server status (under Settings) counts queued, running and failed jobs and
the share of jobs that failed in the last 24 hours.

| Endpoint | |
|---|---|
| `GET /jobs?state=&name=&limit=&page=` | the list, newest first; `count.matching` |
| `GET /jobs/stats` | counts and `failure_percent` |
| `GET /jobs/{id}` | one job with its payload and error |
| `POST /jobs/{id}/retry`, `POST /jobs/{id}/cancel` | `409 STATE_CONFLICT` when the state does not fit |

`select` on `headla:jobs` reads, `update` retries and cancels. Errors are
[problems](problems.md).

## Storage

The queue library keeps its tables in the shared `apalis` schema, which is copied into
`migrations/0001_initial.sql` (so every table of Headla is in that one file) from the exact
version pinned in `Cargo.toml`. A test fails when the library's own migrations change; refresh
the copy together with the version. The library's tables are shared by every Headla schema in a
database, so each project has its own queue name (`headla:<schema>`), and the library gets its own
connection pool (`Db::queue_pool`) whose search path is `apalis, public`.
