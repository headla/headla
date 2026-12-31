# API problems

Every error answer of the Headla API is a **problem details** document
([RFC 9457](https://www.rfc-editor.org/rfc/rfc9457)) with the media type
`application/problem+json`:

```json
{
  "type": "https://headla.com/problems/duplicate-value",
  "title": "Duplicate value",
  "status": 409,
  "detail": "Value for field \"slug\" in collection \"articles\" has to be unique.",
  "instance": "/items/articles",
  "code": "DUPLICATE_VALUE",
  "errors": []
}
```

| Member | Meaning |
|---|---|
| `type` | An address that identifies the kind of problem: `https://headla.com/problems/` plus the code in kebab case. It is the same for every occurrence. |
| `title` | A short name of the kind of problem. Also the same every time. |
| `status` | The HTTP status code. |
| `detail` | What went wrong this time, in a sentence a person can read. |
| `instance` | The path of the request that failed (no query string). |
| `code` | A stable machine-readable code in `UPPER_SNAKE_CASE`. Match on this, not on `detail`. |
| `reference` | Only on server errors: the request's reference, which is also in the server log. Quote it when you ask for help. |
| `errors` | For validation problems, a list of `{"field", "message", "code"}`, one per field that is not valid (see "Why a field is not valid"). An empty list for every other problem. |

### Language

A request may say which language its reader works in with `Accept-Language` (the admin sends the language a person picked). The
`title` and the fixed messages (`Incorrect email or password.`, `Your role can't do this.`, `Token expired.`, ...) are then written
in that language; a message the server builds from names (`Collection "posts" was not found.`), the `errors` messages, `type` and
`code` stay as they are, so a client still matches on `code`. A language Headla does not have, or no header, gives English. The
server has exactly the languages of the admin (`crates/core/locales/<tag>.ftl`), and each has the title of every
problem code. The names and descriptions of the built-in roles and the help of the fields Headla makes (`id`) follow the same header
while nobody has changed them.

Errors never contain SQL, stack traces or names from inside the server. An
`INTERNAL_ERROR` says only "Internal server error." and a `reference`: the
request's `x-request-id`. The cause is in the server log under the same reference.

A `TOO_MANY_ATTEMPTS`, `TOO_MANY_OPEN_REQUESTS` or `TEMPORARILY_UNAVAILABLE` answer also carries a `Retry-After` header with the number of
seconds to wait.

## The naming rule

A `code` is the short form of the problem's `type` (RFC 9457, section 3.1.1: the `type` URI is the primary
identifier of a problem type, so consumers match on it; our `type` is built from the code, below). Both are
**stable once published**: after the first release (Semantic Versioning: the public API is defined by 1.0.0, and
the codes are part of it) a code is only ever **added**, never renamed or reused for another problem. The
rule is that of Google's API Improvement Proposal AIP-193 ("Errors", "Error reason"):

1. **Form.** `UPPER_SNAKE_CASE` that matches `[A-Z][A-Z0-9_]+[A-Z0-9]` (no leading digit, no leading or trailing
   underscore) and is **at most 63 characters**.
2. **A reason.** It says *why* the request failed, in the words of the client's action (`DUPLICATE_VALUE`,
   `UNKNOWN_REFERENCE`, `SECOND_FACTOR_REQUIRED`), not *where* it failed, and it is terse but not a sentence.
3. **No storage detail.** Never a word of the database or of the shape of the data (`RECORD`, `ROW`,
   `COLUMN`, `TABLE`, `KEY`, `SQL`, `PAYLOAD`): the client has no business with how Headla stores things, and the
   storage may change. (So it is `UNKNOWN_REFERENCE` and `DUPLICATE_VALUE`.)
4. **No HTTP status word.** The `status` member already says it, and one status has many reasons: a code is never
   `FORBIDDEN`, `NOT_FOUND`, `CONFLICT`, `METHOD_NOT_ALLOWED`, `UNSUPPORTED_MEDIA_TYPE`, `SERVICE_UNAVAILABLE`
   or `INTERNAL_SERVER_ERROR` alone. (`409` is `DUPLICATE_VALUE`, `STATE_CONFLICT`, `SETUP_CLOSED`: three reasons.)
5. **One problem, one code.** A code is used for one kind of problem, which has one `status` and one `title`; two
   kinds of problem never share a code, and a kind never has two codes. (Two variants of the Rust error type, with
   a message or without, can be the same problem: `PERMISSION_DENIED`, `VALIDATION_FAILED`.)
6. **`type`.** `https://headla.com/problems/` plus the code in lower-case kebab case (`DUPLICATE_VALUE` is
   `duplicate-value`); the page of this file names it under each heading.

## Every code

| Code | Status | `type` | Title |
|---|---|---|---|
| `PERMISSION_DENIED` | 403 | `https://headla.com/problems/permission-denied` | Permission denied |
| `INVALID_BODY` | 400 | `https://headla.com/problems/invalid-body` | Invalid request body |
| `INVALID_QUERY_PARAMETER` | 400 | `https://headla.com/problems/invalid-query-parameter` | Invalid query parameter |
| `INVALID_CREDENTIALS` | 401 | `https://headla.com/problems/invalid-credentials` | Invalid credentials |
| `INVALID_TOKEN` | 401 | `https://headla.com/problems/invalid-token` | Invalid token |
| `TOKEN_EXPIRED` | 401 | `https://headla.com/problems/token-expired` | Token expired |
| `TOO_MANY_ATTEMPTS` | 429 | `https://headla.com/problems/too-many-attempts` | Too many attempts |
| `TOO_MANY_OPEN_REQUESTS` | 429 | `https://headla.com/problems/too-many-open-requests` | Too many open requests |
| `SECOND_FACTOR_REQUIRED` | 401 | `https://headla.com/problems/second-factor-required` | Code required |
| `INVALID_SECOND_FACTOR` | 401 | `https://headla.com/problems/invalid-second-factor` | Invalid code |
| `SECOND_FACTOR_SETUP_REQUIRED` | 403 | `https://headla.com/problems/second-factor-setup-required` | Two-factor setup required |
| `SETUP_REQUIRED` | 403 | `https://headla.com/problems/setup-required` | Setup required |
| `SETUP_CLOSED` | 409 | `https://headla.com/problems/setup-closed` | Setup closed |
| `VALIDATION_FAILED` | 400 | `https://headla.com/problems/validation-failed` | Validation failed |
| `DUPLICATE_VALUE` | 409 | `https://headla.com/problems/duplicate-value` | Duplicate value |
| `STATE_CONFLICT` | 409 | `https://headla.com/problems/state-conflict` | Conflict |
| `PROPERTY_NOT_APPLICABLE` | 422 | `https://headla.com/problems/property-not-applicable` | Property not applicable |
| `UNKNOWN_REFERENCE` | 400 | `https://headla.com/problems/unknown-reference` | Unknown reference |
| `RESOURCE_NOT_FOUND` | 404 | `https://headla.com/problems/resource-not-found` | Not found |
| `UNKNOWN_ROUTE` | 404 | `https://headla.com/problems/unknown-route` | Route not found |
| `UNSUPPORTED_METHOD` | 405 | `https://headla.com/problems/unsupported-method` | Method not allowed |
| `UNSUPPORTED_CONTENT_TYPE` | 415 | `https://headla.com/problems/unsupported-content-type` | Unsupported media type |
| `BODY_TOO_SLOW` | 408 | `https://headla.com/problems/body-too-slow` | Request body too slow |
| `BODY_TOO_LARGE` | 413 | `https://headla.com/problems/body-too-large` | Request body too large |
| `ADDRESS_TOO_LONG` | 414 | `https://headla.com/problems/address-too-long` | Request address too long |
| `UNSERVABLE_RANGE` | 416 | `https://headla.com/problems/unservable-range` | Range cannot be sent |
| `TEMPORARILY_UNAVAILABLE` | 503 | `https://headla.com/problems/temporarily-unavailable` | Service unavailable |
| `REQUEST_TOOK_TOO_LONG` | 503 | `https://headla.com/problems/request-took-too-long` | Request took too long |
| `INTERNAL_ERROR` | 500 | `https://headla.com/problems/internal-error` | Internal server error |

## Problem types

### `PERMISSION_DENIED`
`https://headla.com/problems/permission-denied` · **403** · Permission denied

The caller may not do this: no grant, a field they may read and not write, or a row
policy. A field the caller may not read is not refused this way: it does not exist for the caller (see
"A field the caller may not read"). A missing collection answers the same way on purpose, so the API does not
tell whether a collection exists. (A missing item, or one a row policy hides, is
`RESOURCE_NOT_FOUND`.)

An item the caller may read but whose row policy keeps the caller from changing or
removing it is `PERMISSION_DENIED`, never a field to send, and the `detail` fits the
caller: a person reads that the role may change only items that are
theirs; an API token, which belongs to no person, reads that a policy about the
signed-in person never matches a token; a visitor gets the ordinary refusal; and a
policy that is not about the person is named by its own name.

### `INVALID_BODY`
`https://headla.com/problems/invalid-body` · **400** · Invalid request body

The body is missing, is not JSON, or has a value of the wrong shape (for example
a sign-in picture that is not an http(s) address).

A key stands once in each object of the body, on every route and at every depth. A second one is refused, also when both values are
equal, and the `detail` names it: `{"title":"a","title":"b"}` answers `The body has the key "title" more than once in one object …`.
A key of more than 64 characters is cut after them and ends in `…`. Nothing is saved. The same key in two objects, such as two items of one list, is allowed.

### `INVALID_QUERY_PARAMETER`
`https://headla.com/problems/invalid-query-parameter` · **400** · Invalid query parameter

A query parameter is wrong: an unknown field in `sort` or `filter`, a limit that
is not a number, a day that is not `YYYY-MM-DD`, or a parameter with one value, or a
key in one object of a JSON parameter, that is given twice ([queries.md](queries.md#one-value-or-a-list)).

Every `401` answer carries `WWW-Authenticate: Bearer realm="headla"` (RFC 9110 section 15.5.2); when a token
failed it also names `error="invalid_token"` (RFC 6750 section 3). Every API answer carries
`Cache-Control: no-store`, `X-Content-Type-Options: nosniff` and the other security headers listed in
[auth-security.md](auth-security.md).

### `INVALID_CREDENTIALS`
`https://headla.com/problems/invalid-credentials` · **401** · Invalid credentials

Sign-in failed. The `detail` is always "Incorrect email or password.", whether the
email is unknown, the password is wrong or the account is suspended, so the answer
never tells which accounts exist. The real reason is in the server log and, for
people who may read it, the activity list (`login_failed`).

### `INVALID_TOKEN`
`https://headla.com/problems/invalid-token` · **401** · Invalid token

The bearer token, API token or refresh token is not valid: unknown, revoked, or
signed with another key.

### `TOKEN_EXPIRED`
`https://headla.com/problems/token-expired` · **401** · Token expired

The access token or API token has expired. Trade the refresh token for a new
access token, or make a new API token. A session that timed out (idle or absolute) answers the same way
for its refresh token: sign in again.

### `TOO_MANY_ATTEMPTS`
`https://headla.com/problems/too-many-attempts` · **429** · Too many attempts

Too many requests from one caller in a minute (see "Every other request" in
[auth-security.md](auth-security.md): 600 reads and 120 writes by default), or too many failed
sign-ins for this client address or this email. The `Retry-After` header holds the seconds to wait. For failed sign-ins the `detail` says
"Too many attempts. Try again in N minutes." and the `Retry-After` header holds the
seconds. Each further failure doubles the wait, up to 15 minutes; failures are
forgotten after an hour without a new one. The same limit applies to an email that
has no account, so it says nothing about who has one.

### `TOO_MANY_OPEN_REQUESTS`
`https://headla.com/problems/too-many-open-requests` · **429** · Too many open requests

The client address has 100 requests open at once. A request is open until the client has the whole answer. Nothing was changed, and
the body was not read. Try again when some of them have ended; `Retry-After` says after how many seconds. A program that sends many
requests side by side should send fewer at a time. When everybody gets this answer behind a reverse proxy, `HEADLA_TRUSTED_PROXIES` is not
set: all visitors then count as the one address of the proxy ([connections.md](connections.md#what-one-client-can-hold)).

### `SECOND_FACTOR_REQUIRED`
`https://headla.com/problems/second-factor-required` · **401** · Code required

`POST /auth/login` with a right email and password for an account that has two-factor
sign-in on, and no `otp` in the body. Send the same request again with `otp`: the six-digit
code of the authenticator app, or a recovery code. It is only answered after the password was
right, and it does not count as a failed attempt.

### `INVALID_SECOND_FACTOR`
`https://headla.com/problems/invalid-second-factor` · **401** · Invalid code

The `otp` of a sign-in is not right (a wrong code, a code of an older 30-second step that was
already used, or a recovery code that was already used). It counts like a wrong password for
the rate limit, so five wrong codes in a row start the `TOO_MANY_ATTEMPTS` waits.

### `SECOND_FACTOR_SETUP_REQUIRED`
`https://headla.com/problems/second-factor-setup-required` · **403** · Two-factor setup required

A role of the signed-in person, or a role it is based on, requires two-factor sign-in and they have not set it up. Until
they have, only `GET /users/me` and `GET`/`POST /auth/2fa`, `/auth/2fa/setup` and
`/auth/2fa/enable` answer; everything else is refused with this problem.

### `SETUP_REQUIRED`
`https://headla.com/problems/setup-required` · **403** · Setup required

The project has no superuser yet. Only `GET /setup`, `POST /setup` and
`GET /server/ping` answer until the first-run setup is done (open `/admin`).

### `SETUP_CLOSED`
`https://headla.com/problems/setup-closed` · **409** · Setup closed

`POST /setup` after a superuser exists. Setup runs once.

### `VALIDATION_FAILED`
`https://headla.com/problems/validation-failed` · **400** · Validation failed

A value does not fit its field (empty but required, wrong type, not in the list of
choices). `errors` names each field, says what is wrong and why (see below). A field the caller may neither read nor
write is not named (see "A field the caller may not read").

### `DUPLICATE_VALUE`
`https://headla.com/problems/duplicate-value` · **409** · Duplicate value

The value has to be unique and another record already has it (or a name such as a
collection or an email is taken). When one field holds the value, `errors` names it, with the reason `DUPLICATE_VALUE`.
`errors` is empty when the caller may not know which item holds the value; the server log then keeps the name of the constraint.

### `STATE_CONFLICT`
`https://headla.com/problems/state-conflict` · **409** · Conflict

The request is fine but does not fit the state of the thing it is about: a running
job can't be cancelled, a job that is not failed can't be retried, the roles of a person were changed by
someone else while this change of them was checked, a draft was changed after the version that a publish names.

### `PROPERTY_NOT_APPLICABLE`
`https://headla.com/problems/property-not-applicable` · **422** · Property not applicable

The request is well formed, but it sets a property that the thing it is about cannot have, so the property
would be lost. `POST /fields/{collection}` (and the `fields` of `POST /collections`) and
`PATCH /fields/{collection}/{field}` answer this way when a field that is not a relation is sent a property
only a relation has: `foreign_key_table` (or `related_collection`), `foreign_key_column`, `on_delete`,
`related_field`, `junction_collection` or `junction_field`. A new field that names a collection it cannot point at
is refused earlier, with `400 INVALID_BODY`. A uuid field that points at the users is a link,
not a relation: it may have `foreign_key_table: "users"` and none of the others. A change of a field never sets
these properties, so `PATCH` also refuses a value other than the one the field has, on a relation too (a
relation is re-pointed through `/relations`). `errors` names the property, with the reason `NOT_APPLICABLE`, and
nothing is made or changed. A `null` value is the same as leaving the property out, and a value equal to the one
`GET /fields` shows is no change, so a field read from `GET /fields` can be sent back as it is. A property
may be sent in `schema` and at the top of the body; both values are checked, and a new relation that is given
two different values for one property is refused the same way. `foreign_key_table` and `related_collection` are two
names of one property, so two different collections under the two names are refused and named as
`foreign_key_table`. Otherwise `errors` names the property as it was sent: a change that sends only
`related_collection` is refused naming `related_collection`. Each of these properties is a name, given as text; any
other value (a number, a list) is a wrong type, refused with `400 VALIDATION_FAILED` whose `errors` name the
property, with the reason `INVALID_VALUE`. A new relation made through `POST /fields/{collection}` keeps the collection it points at,
`foreign_key_column: "id"` and its default `on_delete`; any other `on_delete`, and any `related_field`,
`junction_collection` or `junction_field`, is refused the same way (make such a relation through `/relations`).
`POST /relations` refuses an `alias` with the kind `m2o` this way: a many-to-one makes no list on the other side that could have the name.

### `UNKNOWN_REFERENCE`
`https://headla.com/problems/unknown-reference` · **400** · Unknown reference

A relation field points to an item that does not exist, or that the caller may not read. Both answer the same way, so a
hidden item can't be told from a missing one, and nothing is saved. `errors` names the field, with the reason
`INVALID_VALUE`. A link that the item already has is not checked again. When a preset fills in the key of an item that is
gone, the answer has no `errors`: the caller sent no such field. See
[data-model.md](data-model.md#which-items-a-write-may-link).

### `RESOURCE_NOT_FOUND`
`https://headla.com/problems/resource-not-found` · **404** · Not found

The item does not exist, or the caller's row policy hides it. Both answer the same
way, so a hidden item can't be told from a missing one.

### `UNKNOWN_ROUTE`
`https://headla.com/problems/unknown-route` · **404** · Route not found

No such path. A path that exists but does not have the method is `UNSUPPORTED_METHOD`. A request below `/items`, or to `/export`, for a system
collection gets this too, and the detail names the route that answers (`/items/files`: "Read and change it through /files."); see
[data-model.md](data-model.md#system-collections).

### `UNSUPPORTED_METHOD`
`https://headla.com/problems/unsupported-method` · **405** · Method not allowed

The path exists, but not for this method (for example `PUT /items/articles` or
`DELETE /auth/login`). The `Allow` header lists the methods it does have (RFC 9110, section 15.5.6).

### `UNSUPPORTED_CONTENT_TYPE`
`https://headla.com/problems/unsupported-content-type` · **415** · Unsupported media type

The request has a body that is not `application/json` (or `application/…+json`), such as
`text/plain` or `application/x-www-form-urlencoded`, or it has no `Content-Type` at all. Send
`Content-Type: application/json`; a `charset` parameter is fine. The `Accept` header of the answer
names the type that is accepted (RFC 9110, section 15.5.16). A request without a body does not need
a `Content-Type`.

### `BODY_TOO_SLOW`
`https://headla.com/problems/body-too-slow` · **408** · Request body too slow

No byte of the request body arrived for 30 seconds, or the whole body took longer than 60 seconds, so the server stopped waiting and closes the connection
(`Connection: close`; RFC 9110, section 15.5.9). Nothing was changed. Send the request again on a new connection. A slow
upload of a file that keeps moving is not refused, however long it takes; see [connections.md](connections.md#slow-clients).

### `BODY_TOO_LARGE`
`https://headla.com/problems/body-too-large` · **413** · Request body too large

The body of a request to a route that reads JSON is larger than its sender may send (RFC 9110, section 15.5.14): 10 MiB when signed in,
1 MiB when not, and 64 KiB for everybody under `/auth` and `/setup`. Nothing was changed. Send less in
one request, for example the items in several smaller ones. An uploaded file has its own limit, `HEADLA_FILES_MAX_BYTES`
([files.md](files.md)); one over it is `400 VALIDATION_FAILED` for the field `file`.

### `ADDRESS_TOO_LONG`
`https://headla.com/problems/address-too-long` · **414** · Request address too long

The address of the request, with its parameters as they are sent, is longer than 32 KiB (RFC 9110, section 15.5.15). Nothing was read or
changed. Most often a filter holds a long list of keys: send it in several requests, or filter by a field of the related items
([queries.md](queries.md#filters)). An address of more than 64 KiB is refused before Headla reads it, with the same status and no body.

### `UNSERVABLE_RANGE`
`https://headla.com/problems/unservable-range` · **416** · Range cannot be sent

The `Range` header of a request to `/assets/{id}` asks for a part that starts past the end of the file,
or for more than one part. `Content-Range: bytes */<size>` gives the size of the file (RFC 9110,
section 15.5.17). Ask for one range inside the file, or leave the header out for the whole file.

### `TEMPORARILY_UNAVAILABLE`
`https://headla.com/problems/temporarily-unavailable` · **503** · Service unavailable

A part the API needs (the database) does not answer right now, or the server is busy: the memory for uploads or for large
pictures is all in use ([files.md](files.md#limits)), or that for the bodies of all other requests ([connections.md](connections.md#what-one-client-can-hold)),
every database connection that the request may use stayed taken for 5 seconds, too many exports are under way
([performance.md](performance.md#the-time-limit-of-a-query)), or a request waited more than 10 seconds in all for the turns of
its passwords and codes (see "Passwords hashed at the same time" in [auth-security.md](auth-security.md)). `Retry-After`
says how many seconds to wait before the next try. A busy server says so in the `detail`; then nothing was changed, and no
failed attempt was counted.

### `REQUEST_TOOK_TOO_LONG`
`https://headla.com/problems/request-took-too-long` · **503** · Request took too long

A database query of the request ran into its time limit (30 seconds, and 10 for a caller who is not signed in; the operator sets another one with
`HEADLA_QUERY_SECONDS`) and was ended; the change it was part of is not saved. When it waited for another change, such as
an index build, the same request works once that has ended. Otherwise it will most likely take as long again: ask for less
with a `filter`, or add an index to the fields it filters and sorts by
(see [the time limit of a query](performance.md#the-time-limit-of-a-query)). For an export only the wait for a lock
has the limit of the operator; one read of an export ends after 10 seconds when the caller is not signed in.

### `INTERNAL_ERROR`
`https://headla.com/problems/internal-error` · **500** · Internal server error

Something broke inside the server. Nothing about it is sent except the `reference`;
ask the operator to look it up in the log.

## A field the caller may not read

What a caller may not read does not exist for the caller, so an answer never tells that a hidden field is there. The status, the
`code` and the words are those of a field that does not exist; only the name that was sent differs:

| Where the field is named | Answer |
|---|---|
| `filter`, at any depth | `400 INVALID_QUERY_PARAMETER`, `Invalid filter key "{field}" on "{collection}".` |
| `sort` | `400 INVALID_QUERY_PARAMETER`, `Can't sort by unknown field "{field}".` |
| `aggregate` | `400 INVALID_QUERY_PARAMETER`, `Can't aggregate unknown field "{field}".` |
| `fields` | left out of the answer |
| the body of a new or changed item | `400 INVALID_BODY`, `Field "{field}" doesn't exist in collection "{collection}".` |

The same holds for a field of a related item (`author.email`). A relation to a collection the caller may not read leads nowhere: a filter,
a sort or an aggregate through it is refused in the words of an unknown operator or field, and no answer names the collection. A filter on
the key of such a relation is `403 PERMISSION_DENIED`.

A write answers `403 PERMISSION_DENIED` and names the field only when the caller may read the field and not write it. The fields of a
person (`GET /users`) are the same in every project and listed in the API reference, so a refused one is named there.

A value can also be refused in a field that the request did not name: one that needs a value, or one that a default, a preset, a formula or
a rule fills in. An answer to a write names such a field only when the caller may read it, or write it in a new or a changed item. The errors
of other fields are left out of `errors`. When no other error is left, `errors` is empty and `detail` is one general message
(`This item can't be saved: a value that your role may not see is missing or not valid. Ask an administrator.`). The status and the `code`
stay `400 VALIDATION_FAILED`, `409 DUPLICATE_VALUE` or `400 UNKNOWN_REFERENCE`, and the server log keeps the field.

The fields of a version that is put back, of a draft that is published and of a scheduled change were saved earlier, maybe by somebody else.
A refusal of one of them names a field, and the key or value in it, only when the caller may read the field; the right to write it is not
enough. Otherwise the answer is the general one above.

A field that the caller may not write, and one that was deleted since, is left out of a version that is put back. In a draft or a scheduled
change, a field that the caller may neither read nor write is `403 PERMISSION_DENIED` without its name. One that was deleted since gets the
same answer, so that the two cannot be told apart. Who may read every field or write every field has no hidden one, and is told
`400 INVALID_BODY` (`This item can't be saved: a saved value belongs to a field that was changed or deleted since. Ask an administrator.`).
The server log has the name of the field. When a draft is published, its event tells the two apart: `authz_fail` for a hidden field,
`input_validation_fail` for a deleted one.

The server log keeps the real reason: a field that is refused as a missing one is an `authz_fail` event with a `reason` (see
[security/logging.md](security/logging.md)).

## Why a field is not valid

Each entry of `errors` has three members: `field` (the key of the field), `message` (a sentence a person can read) and `code`, the
reason, which is what a client matches on (the same naming rule as the codes of problems). A client shows its own words for a
reason and the `message` only for `INVALID_VALUE`.

| `code` of an entry | Meaning |
|---|---|
| `REQUIRED` | The field needs a value and has none (left out, empty or `null`). |
| `DUPLICATE_VALUE` | The field has to be unique and the value is taken (the problem is a `409 DUPLICATE_VALUE`). |
| `INVALID_VALUE` | The value is not of the type, format or set of choices of the field (also every field error that has no more specific reason). |
| `NOT_APPLICABLE` | The property does not apply to the thing it is sent for, such as a related collection on a field that is not a relation (the problem is a `422 PROPERTY_NOT_APPLICABLE`). |
| `ADMINISTRATOR_ONLY` | Only an administrator may set the value, such as the `id` of a new item in a collection with number keys ([why](data-model.md#who-gives-a-key)). |

Reasons are only ever added.
