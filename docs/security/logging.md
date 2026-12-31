# Logging inventory

What Headla logs at each layer, which events, in which format, where it is kept, who can read it and
for how long. It answers OWASP ASVS 5.0.0 V16.1.1 (an inventory of the logging at each layer),
V16.2.1 to V16.2.5 (metadata, UTC time, only the documented places, a readable format, nothing
sensitive), V16.3 (what is logged) and V16.4 (log injection, integrity, a separate system). The
sources are the OWASP Logging Cheat Sheet and its Logging Vocabulary Cheat Sheet.

Other pages: [data classification](data-protection.md),
[authentication](authentication.md), [sessions and authorization](sessions-and-authorization.md).

## Two logs, two purposes

| | The activity list | The server log |
|---|---|---|
| For | **Changes**: who changed what, when, from where (the audit trail) | **Refusals and the life of the server**: what was refused, what failed, what started and stopped |
| Where | The table `headla_activity` in PostgreSQL; `GET /activity` and the Activity page; and, when an operator turns it on, a separate system ([the log export](#sending-the-logs-to-a-separate-system)) | Standard error of the `headla` process; a service manager, a container runtime or a log shipper takes it from there; and, with the export on, the same sink |
| Format | Rows; `GET /activity` answers JSON | `tracing` text lines, or one JSON object a line with `HEADLA_LOG_FORMAT=json` |
| Time | `timestamptz`, answered and shown in UTC (`…Z`) | UTC, RFC 3339 (`2026-11-26T10:00:00.123456Z`) |
| Read by | A grant on `headla:activity` (administrators by default) | Whoever can read the host's standard error: the operator |
| Kept | 365 days by default (`HEADLA_ACTIVITY_RETENTION_DAYS`, `0` for ever), removed nightly, and not before every export sink has the entry | Not by Headla: the operator's log system decides |
| Protected | Append-only (below), and a copy in a place the application cannot write to when the export is on | By the operator's log system, and a copy in the export sink |
| Secrets | Never; the fields before and after of an item are the item's own values | Never; see "What is never written" |

A request that is refused changes nothing, so it is **not** in the activity list; it is in the server
log. A failed sign-in is the one exception: its real reason is an activity entry (`login_failed`, so an
administrator can see it) and a `warn` line of the server log (not one of the security events below: the
answer to the client is the same for every reason).

## Layers

| Layer | What it logs | Where |
|---|---|---|
| The admin in the browser | Nothing is sent to a server for logging; no analytics, no error reporter | – |
| TLS (the listener, or the proxy in front) | A client that could not finish the handshake (`sys_tls_handshake_fail`, from Headla's own listener); the proxy's access log is the operator's | Server log |
| The API | Every refused request as a security event (below); a server error with its cause under the request reference (`server error`); a rate-limited sign-in; a panic in a handler (`a request handler panicked`); a failed read of the old keys that is made once more (`the old keys could not be read`) | Server log |
| The services | Every change and every sign-in, session and token operation, as an activity entry | Activity list |
| The job queue | The error of a failed job and its attempts (the Jobs page, `GET /jobs`); a panic in a handler; the outbox relay's failures | The job table, and the server log for panics and the relay |
| The process | Start-up, shut-down, a database account with too many rights, a failed connection to PostgreSQL at start-up, an outage of Redis and its end | Server log |
| The log export | A sink that fails and the line when it works again (`the log export fails`, `the log export works again`); never one line per pass | Server log |
| PostgreSQL, Redis, the mail server | Their own logs | The operator's |
| Development mail (`HEADLA_MAIL=log`) | The whole message, with its one-time link, to the log and a folder: **development only**; with a real transport nothing of a message is logged | Server log, and the folder of HEADLA_MAIL_DIR |

Nothing else is written: the build has no other log sink than standard error and the export sink the operator
names (no logging library for any other destination is in the build), so ASVS V16.2.3 holds for the documented places above.

## Security events in the server log

One structured `tracing` event each, target `headla::security`, with the request reference, the client
address, the actor, the method, the path, the status, the problem code and, for a validation failure, the
names of the fields. The names follow the OWASP Logging Vocabulary where it has one. They are written at
`warn` (a refusal), `info` (the life of the process) or `error` (a failed connection). The default filter,
`warn,headla::security=info`, shows them all; `RUST_LOG` changes it.

| Event | Level | When | Vocabulary |
|---|---|---|---|
| `authz_fail` | warn | The caller may not do this (`403 PERMISSION_DENIED`). Also when the answer hides that something was refused, because the caller may not know that the field or collection exists (the old key of a renamed field included): the status and the code are then those of a missing one (`400`), and `reason` at the end says what was refused | `authz_fail` |
| `authn_token_invalid` | warn | An access token or API token was refused (`401 INVALID_TOKEN`; at `GET /server/info` the caller gets the public answer) | added in the vocabulary's style (`authn_token_reuse` is for a revoked token) |
| `session_expired` | warn | An access token had run out (`401 TOKEN_EXPIRED`) | `session_expired` |
| `input_validation_fail` | warn | A value did not pass validation (`400`, `413`, `415`); the field names, never the values. A field that the answer may not name is in `reason` at the end, here and in `business_rule_fail`. So is a saved field that was deleted before a draft was published: no right was refused, also when the answer is `403` | `input_validation_fail` |
| `excess_rate_limit_exceeded` | warn | A rate limit refused the request, or its address had too many requests open (`429`) | `excess_rate_limit_exceeded` |
| `sequence_fail` | warn | A step out of order: first-run setup or two-factor set-up not done | `sequence_fail` |
| `business_rule_fail` | warn | A rule of the application refused the request (`409 STATE_CONFLICT`, `409 DUPLICATE_VALUE`): the last active administrator would go, a role would require two-factor sign-in of someone without it, a value is taken. The route and the code, never a value | added in the vocabulary's style (ASVS V16.3.3: "attempts to bypass the security controls, such as ... business logic") |
| `slow_client` | warn | A client sent its request too slowly ([the limits](../connections.md#slow-clients)): the body stood still or took too long as a whole (`408 BODY_TOO_SLOW`), or the headers did not arrive in time. The second has no request and no answer: the line then holds the address of the connection (behind a proxy, the address of the proxy) and `reason`. A client that is idle between two requests is not logged | added in the vocabulary's style |
| `activity_retention` | warn | The retention job removed entries of the activity list, and how many | – |
| `renewal_lookup_failed` | warn | The renewal limit could not read whether a refresh token it does not know as current was replaced or ended; the token counts toward the address's limit as an unknown one | – |
| `renewal_grace_failed` | warn | After such a failed read, a browser's renewal tried the race grace for the token and the database refused; the token still counts as an unknown one | – |
| `two_factor_key_not_opened` | error | The stored key of an authenticator app was sealed with another server secret, or is damaged, so its codes are refused as wrong ones. **One line for each cause after each start**: one for damaged values, and one for each missing key of the server secret with its ID; never a secret or a sealed value | – |
| `role_address_refused` | warn | A caller was refused because a role of theirs may not be used from their address: the person or the API token, and the address, never the list. The answer is the `authz_fail` above, which cannot name the caller | – |
| `log_events_dropped` | warn | The log export could not store the security events while the database refused, and the queue of 10,000 dropped the oldest; how many, once the export stores again | – |
| `sys_startup` | info | `headla` or `headla worker` started (version, TLS, workers) | `sys_startup` |
| `sys_shutdown` | info | The process is stopping on purpose | `sys_shutdown` |
| `sys_connect_fail` | error | PostgreSQL could not be reached at start-up, or Redis could not be used (at start-up or later: down, too slow, a certificate that is refused). **One line per outage**, with the reason, not one per cache miss | – |
| `sys_connect_ok` | info | Redis answered again after an outage that was logged | – |
| `sys_tls_handshake_fail` | info | A client could not finish the TLS handshake | – |
| `sys_database_account` | warn | A start with a database on another machine whose account is a superuser or has `BYPASSRLS`: the account and the rights it does not need ([the account of Headla](../connections.md#the-account-of-headla)). For a database on this machine the start only prints a line | – |

Each of the request events is counted per kind for the life of the process, `GET /server/security-events`
(needs a select grant on `headla:settings` without a column list).

**What is a security event here, for ASVS V16.3.3 and V16.3.4.** The events defined in this document are
these; an attempt to get past input validation (`input_validation_fail`), a business rule
(`business_rule_fail`), an anti-automation limit (`excess_rate_limit_exceeded`, `slow_client`), an authorization
(`authz_fail`) or an authentication (`authn_token_invalid`, `session_expired`) is one. A security control
that fails is `sys_connect_fail` (PostgreSQL or Redis, with the reason: a refused TLS certificate is in it),
`sys_tls_handshake_fail` (a client's handshake) and `activity_retention` (the audit trail lost entries).

A sample line (text form):

```
2026-11-26T10:00:00.123456Z  WARN headla::security: event=authz_fail request=7b1c… client=203.0.113.7 actor=3f2a… method=PATCH path=/settings status=403 code=PERMISSION_DENIED fields=[] event="authz_fail"
```

## Activity entries

Every change of an item, a user, a role, a grant, a collection, a field, a setting, a token or a job, and
every sign-in related operation, is an entry with the action, the person (or `token:<id>`), the collection,
the item, the client address, the request reference and the fields before and after. These are the actions
(the list in `crates/core/src/activity/audit.rs`, each with a readable label in the admin):

`create`, `update`, `rename`, `delete`, `login`, `login_failed`, `logout`, `invite`, `invite_accepted`,
`password_changed`, `password_reset_requested`, `password_reset`, `email_change_requested`, `email_changed`,
`two_factor_enabled`, `two_factor_disabled`, `two_factor_codes_renewed`, `two_factor_reset`, `session_ended`,
`sessions_ended`, `secret_rotated`, `revoke`, `cancel`, `retry`, `password_added`, `identity_linked`,
`identity_unlinked`, `identity_signed_up`, `account_locked`, `account_unlocked`.

A successful `login` says which factors proved who it was: `password`, `password+totp` or
`password+recovery_code`, or the provider that proved it (`google`, `microsoft`, `github`, `oidc`) with `+totp` when a code followed.
An `identity_linked` entry names the provider and how it was linked (`email`, `signup`, `profile`), never a token. A `secret_rotated` entry names the key ids, the version of the sealed format and counts, never a secret.

## What is never written

No password, token, one-time link, recovery code, two-factor secret, key, sealed value or submitted
value is written to either log (OWASP Logging Cheat Sheet, "Data to exclude"; ASVS V16.2.5). The
security events name the **fields** of a failed validation, not what was typed; every type that holds
a secret prints `[redacted]` for it under `{:?}`; an email that does not look like one (people
sometimes type their password into that box) is never written.

## Log injection

Whatever came from the request (a path, a request reference, the name of a field in a JSON body) is
written through `headla_core::log::safe`: a line break, an escape character or any other control
character becomes a visible escape such as `\n` or `\u{1b}`, a backslash is doubled and a long value is cut
at 200 characters, so one event is always one line and a value cannot start a line that looks like
another event (CWE-117; OWASP Logging Cheat Sheet, "Log Injection"; ASVS V16.4.1).

## How much a request can write

Nothing that a visitor sends gets into the server log or the activity list without a limit, so nobody can fill the disk with a few
requests:

| Text | What is kept |
|---|---|
| The id of a request (`x-request-id`) | An id of 1 to 64 characters of `A-Z a-z 0-9 . _ -`; for any other Headla makes its own |
| The client address | Only an address that can be read as one |
| The name of the program (`User-Agent`) | The first 300 characters |
| The email typed at a sign-in | An email address of at most 254 characters; anything else is written as `(not an email address)` |
| The reason of a failed sign-in | A fixed word of Headla |
| The path, the method and the reason of a security event | The first 200 characters of each |
| The names of the refused fields of a security event | The first 20 names, 200 characters of each |
| The cause of a server error | The first 2,000 characters |
| The method and the path that stand before each line of a request at `debug` (`RUST_LOG=debug` or `tower_http=debug`) | The first 200 characters of each; the query is left out, because it may hold a token or a typed value |
| The values of an item that the public role may write | What fits in the body of one request ([limits.md](../limits.md#for-one-request)) |

## Format and time

The server log is the readable `tracing` text by default. `HEADLA_LOG_FORMAT=json` writes one JSON object
a line (`timestamp`, `level`, `target`, `fields`), which a log processor reads without a parser written for
Headla (ASVS V16.2.4). Both
carry UTC times. Headla reads the host's clock; keeping the clocks of the machines in step (NTP) is the
operator's (V16.2.2).

## Integrity of the activity list

The list is the audit trail, so the database does not let it be changed (OWASP Logging Cheat Sheet, "Attacks
on Logs", "Integrity"; ASVS V16.4.2):

* a trigger refuses `UPDATE`, `DELETE` and `TRUNCATE` on `headla_activity` for every role, the connection
  user the application runs as included;
* the request roles have no right to try, and cannot run the one removal function;
* entries leave only through `headla_forget_activity(cutoff, exported_to)`, a function owned by the
  `headla_retention` role, which the nightly retention job (`activity.retention`, 03:45 UTC) calls with the
  age from `HEADLA_ACTIVITY_RETENTION_DAYS` (and, while the log export is on, the id every sink has sent); each run is a `activity_retention` event in the server log. The demo
  seeding calls it once to drop the entries its own set-up wrote.

What this does not do: the **owner of the database** can drop the trigger, and a person with that access can
change anything. It guards the application, its injection bugs and the request roles, not the database's
owner. That is what the log export is for (next section): a copy of every entry in a place the application
cannot write to.

## Sending the logs to a separate system

OWASP ASVS 5.0.0 V16.4.3 asks that logs are "securely transmitted to a logically separate system for
analysis, detection, alerting and escalation", so that if the application is breached the logs are not
compromised, and the OWASP Logging Cheat Sheet ("Attacks on Logs", "Integrity"; "Deployment and operation")
says to protect logs by sending them where the application cannot write. Headla does it for the activity
list and the security events when the operator names a **sink**; with no sink nothing is sent (the default).

The sinks are a registry: each sink names the variables it reads and checks them, and
[reference/log-export.md](../reference/log-export.md) is written from the sinks (a new sink is documented by its own module). The
sinks that exist:

| Variable | Meaning |
|---|---|
| `HEADLA_LOG_EXPORT_FILE` | An **append-only file** of JSON lines (created for its owner only, each batch flushed to disk before it counts as sent). Make it append-only for the application's account (`chattr +a` on Linux, a file owned by another account that Headla may only append to through a mount, or a log shipper that moves it away) |
| `HEADLA_LOG_EXPORT_URL` | A **webhook**: each batch is one `POST` of `{"version":1,"entries":[…]}`. `https://` to another machine; `http://` only on this machine or when `export` (or the host) is named in `HEADLA_ALLOW_PLAINTEXT` |
| `HEADLA_LOG_EXPORT_SECRET` | The key that signs every webhook delivery: at least 32 characters (`openssl rand -hex 32`); required with the URL, and the start fails without it |

Either or both. What each entry looks like (one JSON object):

* `{"kind":"activity","id":812,"time":"2026-11-26T10:00:00.123456Z","action":"update","user":"3f2a…","collection":"articles","item":"7","ip":"203.0.113.7","request":"7b1c…","before":{…},"after":{…}}`
  for every entry of the activity list, in the order of `id`;
* `{"kind":"security","seq":41,"stored":true,"time":"…","event":"authz_fail","message":"event=authz_fail request=… path=/settings status=403 …"}`
  for every security event of the server log (the table above), in the order they were stored: `seq` is the id of the
  stored event, which `"stored":true` says.

**Nothing twice, nothing lost, in order** (the model is the outbox relay of [`docs/jobs.md`](../jobs.md)):

* An **offset** per sink, `headla_export_offsets.last_id`, says how far the activity list has been sent. The
  exporter takes the offset row (`FOR UPDATE SKIP LOCKED`, so two instances never send the same batch),
  reads the next 200 entries in `id` order, gives them to the sink and moves the offset **only after the sink
  accepted them** (a file: written and flushed; a webhook: a `2xx` answer), in the same transaction.
* An entry's `id` is taken when it is written and it may commit after a higher one; the read waits for the
  transactions that are still writing (`LOCK TABLE headla_activity IN SHARE MODE` for the length of the read),
  so no entry commits below one that was already sent.
* A sink that is down, slow or answers an error loses nothing: the offset stays and the same entries are sent on
  the next pass (every 2 seconds). The sinks are served side by side, so one that is stuck keeps nothing from another in the same pass,
  also not in the last pass of a stop. The log has one line when a sink starts to fail and one when it works again.
* A restart goes on where the offset says. A webhook delivery whose answer was lost is sent again (at least
  once): every delivery has `X-Headla-First-Id` and `X-Headla-Last-Id`, and every entry its `id`, so the receiver
  drops what it has. A **file** also says how far it was written (its last activity line), so a crash between
  the write and the offset repeats nothing in the file, and the offset catches up. That counts only when the file
  names an entry that exists: a file ahead of the database (a restore, a reset sequence, two installations writing
  to one file) moves nothing, so no later entry is skipped.
* The nightly **retention keeps an entry until every sink has it**: `headla_forget_activity(cutoff, exported_to)`
  removes only entries at or below the lowest offset of the sinks that are on. A sink that never sent holds the
  retention at 0, so turning the export on before the first sent entry loses nothing.
* The **security events** are stored before they are sent. A layer of the log copies each
  `headla::security` event, whatever `RUST_LOG` says about standard error, into a queue of 10,000 that wakes the
  exporter; a tenth of a second later (so a burst is one pass, not one per event) the exporter writes the queued events
  to `headla_security_events` (one row each, in order, in one statement) and then sends them, after the activity entries, with an offset per sink under the key
  `security:<sink>`. An event is in the database before any sink has it, so a process that is killed after that is
  sent by the next one, once and in order. The window that remains is the moment between the copy and the write
  (about a tenth of a second): an event still in the queue then is not stored, and the line on standard error was written. When
  the database refuses for long, the oldest queued events are dropped at 10,000; the export says so as a
  `log_events_dropped` event once it stores again. A file sink also says how far it has written the security events
  (its last line with `"stored":true`; an older line is never read as a stored id), so a crash between the write and
  the offset repeats nothing; a webhook gets each security batch at least once (a
  receiver drops an event whose `seq` it has).
* The stored security events leave the table only when **every sink has sent them**: the exporter removes the rows
  up to the lowest security offset of the sinks that are on (`headla_forget_security_events`), on the timer (every 2
  seconds), not after every wake. They are stored only
  while a sink is on.

**The webhook's signature.** `X-Headla-Timestamp` is the Unix time of the delivery and `X-Headla-Signature` is
`sha256=` and the lower-case hexadecimal HMAC-SHA256 (RFC 2104, FIPS 198-1) of `{timestamp}.{body}` under the
secret. The receiver recomputes it with the same secret, compares it in constant time and refuses a delivery
whose timestamp is too old. In shell: `printf '%s.%s' "$TS" "$BODY" | openssl dgst -sha256 -hmac "$SECRET"`.

**Why this makes V16.4.3 hold.** The sink is another system that the application's own account cannot change:
a breach of the application, or of the database's owner, can stop new entries from being sent but cannot
rewrite what was sent, and a sink that fails is a logged event, not silence. What the operator still owns:
the sink's own protection (access, retention, alerting on a gap in `id`), and the clock.

## Retention at a glance

| What | Kept |
|---|---|
| Activity entries | 365 days (`HEADLA_ACTIVITY_RETENTION_DAYS`), and with the log export on, until every sink has them |
| Security events of the log export | Only while a sink is on: stored until every sink has sent them, then removed |
| Finished jobs | 7 days; failed jobs until retried or removed |
| Ids of sent messages, used and expired links, sessions that timed out | Removed nightly (a day after, 7 days for message ids) |
| The server log | The operator's decision |
