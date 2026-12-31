# API: Settings and operation

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/settings.json`: do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing either.

The settings of the project, [webhooks](../webhooks.md), [background jobs](../jobs.md), the activity log and the state of the server. The token, the errors and every other part are in [api.md](api.md).

## Routes

### `GET /`

Needs no token.

**Answers**

* `200`: What this API is, the project's name, and the addresses of the OpenAPI document and of `/server/info`. Holds: object with `data` ([About](#about))
* `303`: A browser (`Accept: text/html`) is sent to the admin at `/admin/`

**Errors**

* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/
```

### `GET /activity`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `limit` | query | whole number | no | How many entries to answer with, at most 10,000 (the server can set another number); a larger number is a 400. `GET /jobs` and the versions of an item or a file answer 200 at most, whatever larger number is asked for. -1 and 0 are read by each route in its own way: `GET /activity`, `GET /users` and `GET /roles` answer every entry for -1 (a 400 when there are more than an answer holds) and none for 0, `GET /jobs` answers 25 (its default) for both, and the versions of an item answer 1 entry for both. Left out, `GET /users` and `GET /roles` answer every entry as for -1, the others a page. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. `GET /users` and `GET /roles` have no default `limit`: there a `page` without a `limit` is a 400, and so is one with a `limit` of -1. At least 0. |
| `sort` | query | text | no | The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first. |
| `collection` | query | text | no | Only the changes of this collection. |
| `item` | query | text | no | With `collection`: only the changes of this item, by its key. |
| `action` | query | one of `create`, `update`, `rename`, `delete`, `login`, `login_failed`, `logout`, `invite`, `invite_accepted`, `password_changed`, `password_reset_requested`, `password_reset`, `email_change_requested`, `email_changed`, `two_factor_enabled`, `two_factor_disabled`, `two_factor_codes_renewed`, `two_factor_reset`, `secret_rotated`, `session_ended`, `sessions_ended`, `revoke`, `cancel`, `retry`, `password_added`, `identity_linked`, `identity_unlinked`, `identity_signed_up`, `account_locked`, `account_unlocked` | no | Only the changes of this kind. |
| `user` | query | text | no | Only the changes made by this person, by their id. |
| `from` | query | text (a date) | no | Only the changes on or after this day (`YYYY-MM-DD`). |
| `to` | query | text (a date) | no | Only the changes on or before this day (`YYYY-MM-DD`). |
| `zone` | query | text | no | The time zone `from` and `to` are days of, by its IANA name (`Europe/Berlin`); UTC when not given. A name that is no zone is a 400. |
| `role` | query | text | no | Only the changes of this role: the role, its grants and its row policies. |

**Answers**

* `200`: Changes, newest first unless sorted with `sort`; filter with `collection`, `item`, `action`, `user`, `from`, `to` and `role` (one role, its grants and its row policies). Each entry carries `request_id` and, for items, the changed fields `before` and `after` the caller may read. Holds: object with `data` (list of [Entry](#entry))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/activity \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'collection=articles' \
  --data-urlencode 'action=update' \
  --data-urlencode 'limit=20'
```

### `GET /jobs`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `limit` | query | whole number | no | How many entries to answer with, at most 10,000 (the server can set another number); a larger number is a 400. `GET /jobs` and the versions of an item or a file answer 200 at most, whatever larger number is asked for. -1 and 0 are read by each route in its own way: `GET /activity`, `GET /users` and `GET /roles` answer every entry for -1 (a 400 when there are more than an answer holds) and none for 0, `GET /jobs` answers 25 (its default) for both, and the versions of an item answer 1 entry for both. Left out, `GET /users` and `GET /roles` answer every entry as for -1, the others a page. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. `GET /users` and `GET /roles` have no default `limit`: there a `page` without a `limit` is a 400, and so is one with a `limit` of -1. At least 0. |
| `state` | query | one of `queued`, `running`, `done`, `failed`, `cancelled` | no | Only the jobs in this state. |
| `name` | query | text | no | Only the jobs of this kind, by its name. |

**Answers**

* `200`: Jobs, newest first, filtered by `state` (queued, running, done, failed, cancelled) and `name`, paged with `limit` (25 when left out) and `page` or `offset`; `count.matching` is how many match. Holds: object with `count` ([Counts](#counts)), `data` (list of [Job](#job))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/jobs \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'state=failed' \
  --data-urlencode 'limit=20'
```

### `GET /jobs/stats`

**Answers**

* `200`: How many jobs are queued, running, failed and cancelled, and how many finished or failed in the last 24 hours. Holds: object with `data` ([Stats](#stats))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/jobs/stats \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /jobs/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: One job with its payload, attempts and error. Holds: object with `data` ([Job](#job))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such job
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/jobs/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /jobs/{id}/cancel`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: The cancelled job. Holds: object with `data` ([Job](#job))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The job has started or is finished
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/jobs/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/cancel \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /jobs/{id}/retry`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: The job, queued again with all its runs. Holds: object with `data` ([Job](#job))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The job is not failed or cancelled
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/jobs/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/retry \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /server/health`

Needs no token.

**Answers**

* `200`: PostgreSQL and Redis status, with no `data` around it. Holds: [Health](#health)

**Errors**

* `429`: Too many requests: wait the seconds of `Retry-After`
* `503`: PostgreSQL is down

**Example**

```sh
curl https://cms.example.com/server/health
```

### `GET /server/info`

**Answers**

* `200`: The project's name and whether it is a demo, for everybody; `version`, `storage` and `cache` only with a select grant on headla:settings without a column list. A refused token gets the answer for everybody. Holds: object with `data` ([ServerInfo](#serverinfo))

**Errors**

* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/server/info \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /server/openapi`

Needs no token.

**Answers**

* `200`: This OpenAPI document: every route of the API. It names the major version only. Holds the bytes: `application/openapi+json`

**Errors**

* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/server/openapi
```

### `GET /server/ping`

Needs no token.

**Answers**

* `200`: pong. Holds: text

**Example**

```sh
curl https://cms.example.com/server/ping
```

### `GET /server/security-events`

**Answers**

* `200`: How many security events of each kind this process has logged since it started (needs a select grant on headla:settings without a column list). Holds: object with `data` ([EventCounts](#eventcounts))

**Errors**

* `401`: The token is not valid or ran out
* `403`: Not allowed
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/server/security-events \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /settings`

**Answers**

* `200`: The settings you may read: the public ones (project name, default language, sign-in picture) also without signing in; the others with a select grant on headla:settings. `secret_warning` is there only when the server secret is kept in the database of a server that other machines can reach, for a signed-in caller whose grant has no column list. Holds: object with `data` ([Settings](#settings))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/settings \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /settings`

**Body** (`application/json`): object

**Answers**

* `200`: The changed settings. Holds: object with `data` ([Settings](#settings))

**Errors**

* `400`: Invalid settings, field by field (application/problem+json)
* `401`: The token is not valid or ran out
* `403`: The caller may not change one of these settings, and nothing was saved: the mail server and the from address (`smtp_*`, `mail_from`) are changed by an administrator only, a value that is sent as it is counts as no change
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/settings \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"project_name":"My project","password_min_length":16}'
```

### `POST /settings/mail/test`

**Body** (`application/json`): [TestMail](#testmail)

**Answers**

* `202`: A test email was queued; a worker sends it (see the Jobs page if it fails). Holds: object with `data` ([TestMailQueued](#testmailqueued))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: Email is not set up
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/settings/mail/test \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"to":"ada@example.com"}'
```

### `GET /webhooks`

**Answers**

* `200`: Every webhook, newest first (never the signing key). Holds: object with `data` (list of [Webhook](#webhook))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/webhooks \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /webhooks`

**Body** (`application/json`): [WebhookBody](#webhookbody)

**Answers**

* `201`: The new webhook, with its signing key (shown only this once). Holds: object with `data` ([Webhook](#webhook))

**Errors**

* `400`: A field is not valid: the problem lists each field with its reason (application/problem+json)
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/webhooks \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "name": "Rebuild the website",
  "url": "https://build.example.com/hook",
  "collections": [
    "articles"
  ],
  "events": [
    "created",
    "updated",
    "deleted"
  ]
}'
```

### `GET /webhooks/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: One webhook. Holds: object with `data` ([Webhook](#webhook))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such webhook
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/webhooks/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /webhooks/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Body** (`application/json`): [WebhookBody](#webhookbody)

**Answers**

* `200`: The webhook after the change. Holds: object with `data` ([Webhook](#webhook))

**Errors**

* `400`: A field is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such webhook
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/webhooks/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"enabled":false}'
```

### `DELETE /webhooks/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `204`: Deleted, with its deliveries

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such webhook
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/webhooks/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /webhooks/{id}/deliveries`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: The latest attempts to deliver (at most 100), newest first, with their status. Holds: object with `data` (list of [Delivery](#delivery))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such webhook
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/webhooks/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/deliveries \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /webhooks/{id}/secret`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: The webhook with a new signing key (shown only this once); the old key stops working. Holds: object with `data` ([Webhook](#webhook))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such webhook
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/webhooks/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/secret \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /webhooks/{id}/test`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: A signed test delivery was sent now, with no retry; the answer is the record of the attempt (its status says whether the receiver answered). Holds: object with `data` ([Delivery](#delivery))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such webhook
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/webhooks/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/test \
  -H "Authorization: Bearer $TOKEN"
```

## Shapes

### About

`GET /` for a program: what this API is, the project's name, and where to read on. A browser is sent to the admin.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `links` | [AboutLinks](#aboutlinks) | yes |  |
| `name` | text | yes |  |
| `project` | text | yes |  |

### AboutLinks

Where the root points. It keeps no list of routes: the OpenAPI document has them.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `info` | text | yes | The address of the project line of the server. |
| `openapi` | text | yes | The address of the OpenAPI document. |

### Checks

What each part of the server says about itself.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `postgres` | text | yes |  |
| `redis` | text | yes |  |

### Counts

The counts of a list: `all` (every entry the caller may read), `matching` (the entries the filter and search find) and `estimate` (about as many as `matching`, from the database's statistics: fast on any size).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `all` | whole number | no |  |
| `estimate` | whole number | no |  |
| `matching` | whole number | no |  |

### Delivery

One attempt to deliver, as `GET /webhooks/{id}/deliveries` lists it (newest first) and `POST /webhooks/{id}/test` answers.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `at` | text | yes |  |
| `attempt` | whole number | yes | Which attempt of the delivery this is, from 1. At least 0. |
| `collection` | text or `null` | no |  |
| `delivery` | text | yes | The id the receiver also gets in the body; every attempt of one delivery has the same. |
| `duration_ms` | whole number | yes | At least 0. |
| `error` | text or `null` | no | Why the attempt failed (never the receiver's answer). |
| `event` | text | yes | `item.created`, `item.updated`, `item.deleted` or `webhook.test`. |
| `http_status` | whole number or `null` | no | The status the receiver answered with, when it answered. At least 0. |
| `id` | text | yes |  |
| `item` | text or `null` | no |  |
| `status` | text | yes | `ok`, `retry` (failed, and tried again later) or `failed` (failed, no attempts left). |
| `webhook` | text | yes |  |

### Entry

One entry of the activity list, as `GET /activity` shows it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `action` | text | yes | `create`, `update`, `login_failed`, …. |
| `after` | object or `null` | no | The same fields after the change (a delete has none). A decimal is a text, as in the item. |
| `before` | object or `null` | no | The changed fields before the change (a create has none). A decimal is a text, as in the item. |
| `collection` | text | yes |  |
| `id` | whole number | yes |  |
| `ip_address` | text or `null` | no | Client address of the change; none for Headla's own work. |
| `item` | text | yes |  |
| `request_id` | text or `null` | no | The request that made the change (`x-request-id`). |
| `timestamp` | text | yes |  |
| `user` | text or `null` | no | The person (their id, or `token:…` for an API token); none for Headla's own work and for a sign-in that failed. |
| `user_agent` | text or `null` | no | The client (`User-Agent`) of the change; none for Headla's own work and for entries made before it was recorded. |

### EventCounts

How many events of each kind (`login_failed`, `rate_limited`, …) this process logged, by the kind's name.

It is: object with any member (whole number).

### Health

`GET /server/health` (the body is this, with no `data` around it).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `checks` | [Checks](#checks) | yes |  |
| `status` | text | yes |  |

### Job

One job as `GET /jobs` and `GET /jobs/{id}` show it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `attempts` | whole number | yes | Runs so far. At least 0. |
| `done_at` | text or `null` | no | When it last finished a run. |
| `error` | text or `null` | no | Why the last run failed, or why it was cancelled. |
| `id` | text | yes |  |
| `max_attempts` | whole number | yes | Runs the job gets in all. At least 0. |
| `name` | text | yes | The job's name, such as `webhook.send`. |
| `payload` | any value | yes | The payload the job was queued with. |
| `run_at` | text | yes | When it may run. |
| `state` | text | yes | `queued`, `running`, `done`, `failed` or `cancelled`. |
| `version` | whole number | yes | At least 0. |

### ProjectLine

The project line of `GET /server/info`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `project_name` | text | yes |  |

### ServerInfo

`GET /server/info`: the project line for everybody; the version, the storage and the cache only for a signed-in caller who may read the project settings, and left out for anybody else.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `cache` | text | no |  |
| `demo` | `true` or `false` | yes | A demo project (made with `--demo`). |
| `project` | [ProjectLine](#projectline) | yes |  |
| `storage` | text | no |  |
| `version` | text | no |  |

### Settings

The settings the caller may see (`GET /settings`, and the answer of a change), or what a change holds.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `account_lock_failures` | whole number or `null` | no | Failed sign-ins of one account that lock it. At least 0. |
| `account_lock_minutes` | whole number or `null` | no | Minutes an account stays locked. At least 0. |
| `check_breached_passwords` | `true` or `false` or `null` | no |  |
| `default_language` | text or `null` | no |  |
| `default_time_zone` | text or `null` | no | The time zone of people who chose none. `null`: the field is shown and each browser's own zone is used. |
| `keep_camera_data` | `true` or `false` or `null` | no | Photos keep what their camera wrote beside the picture: the place, the time, the device. |
| `mail_from` | text or `null` | no |  |
| `password_min_length` | whole number or `null` | no | At least 0. |
| `project_name` | text or `null` | no |  |
| `secret_warning` | text | no | No setting: what is wrong with where the server secret is kept, and the way out. Only while something is, and only for a signed-in caller who may read every setting. |
| `session_absolute_days` | whole number or `null` | no | At least 0. |
| `session_idle_hours` | whole number or `null` | no | At least 0. |
| `session_unremembered_hours` | whole number or `null` | no | At least 0. |
| `signin_image_side` | text or `null` | no |  |
| `signin_image_url` | text or `null` | no | `null`: the field is shown and there is no picture. |
| `smtp_host` | text or `null` | no |  |
| `smtp_password_set` | `true` or `false` or `null` | no | Whether a password is saved (the password itself is never shown). |
| `smtp_port` | whole number or `null` | no | At least 0. |
| `smtp_security` | text or `null` | no |  |
| `smtp_username` | text or `null` | no |  |
| `two_factor_offer_closed` | `true` or `false` or `null` | no | The offer to require two-factor sign-in of administrators was answered. |

### Stats

The counts of the queue, as `GET /jobs/stats` shows them.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `cancelled` | whole number | yes |  |
| `done_24h` | whole number | yes | Jobs done in the last 24 hours. |
| `failed` | whole number | yes |  |
| `failed_24h` | whole number | yes | Jobs that ended failed in the last 24 hours. |
| `failure_percent` | number or `null` | no | The share of the jobs finished in the last 24 hours that failed, in percent; null when none finished. |
| `queued` | whole number | yes |  |
| `running` | whole number | yes |  |

### TestMail

`POST /settings/mail/test`: where to send it (empty: the signed-in person).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `to` | text or `null` | no |  |

### TestMailQueued

The answer of `POST /settings/mail/test`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `queued` | `true` or `false` | yes |  |
| `to` | text | yes |  |

### Webhook

One webhook, as `GET /webhooks` lists it. The `secret` (the key that signs every delivery) is only in the answer that makes the webhook or renews its key, once, and never in a list.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collections` | list of text | yes | The collections it listens to; none listed means every collection. |
| `created` | text | yes |  |
| `enabled` | `true` or `false` | yes |  |
| `events` | list of text | yes | `created`, `updated` and `deleted`: the ones it listens to. |
| `id` | text | yes |  |
| `name` | text | yes |  |
| `secret` | text or `null` | no |  |
| `updated` | text | yes |  |
| `url` | text | yes | Where the deliveries go: `https://`, or `http://` for this machine. |

### WebhookBody

`POST /webhooks` and `PATCH /webhooks/{id}`: what a person gives; a field that is left out stays as it is (a new webhook needs a name, an address and at least one event).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collections` | list of text or `null` | no |  |
| `enabled` | `true` or `false` or `null` | no |  |
| `events` | list of text or `null` | no |  |
| `name` | text or `null` | no |  |
| `url` | text or `null` | no |  |

