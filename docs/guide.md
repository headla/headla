# Guide

How the parts of Headla work, in short, with a link to the page that says more. To install it, start with [install.md](install.md).

## HTTPS

Headla can serve HTTPS itself (rustls, TLS 1.3 and 1.2 only): set `HEADLA_TLS_CERT` and `HEADLA_TLS_KEY`
(PEM files) and `HEADLA_PUBLIC_URL=https://…`; `SIGHUP` reads the files again after a renewal. Every
answer then carries `Strict-Transport-Security`, and there is no plain port. Or run it behind a proxy
that ends TLS ([below](#behind-a-reverse-proxy)). Links in email need an `https://` public address on any machine but this one:
until `HEADLA_PUBLIC_URL` is one, no invite or reset is sent. Connections to PostgreSQL, Redis and the
mail server on another machine must be encrypted (PostgreSQL with `sslmode=verify-full`; `require` does not
check the certificate), and Headla refuses to listen on an address other machines can reach without a
certificate or a trusted proxy, unless `HEADLA_ALLOW_PLAINTEXT` names them (`redis,db.internal`, `listen`). Examples for Caddy and nginx, and everything about these settings, are in
[docs/connections.md](connections.md).

## Controls and formats of a field

Next to its data type, a field has a **control** (how the value is edited: text, long text, Markdown, rich
text, dropdown, radio buttons, checkboxes, toggle, slider, colour, date, time, tags, relation picker, code or
JSON) and a **format** (how it is shown in tables: plain, badge with a colour per value, yes/no, relative date,
formatted date, number with unit, link, related item title), each with typed options that are checked when
the field is saved. They come from the data type when nothing is set. See
[docs/controls-and-formats.md](controls-and-formats.md). Relations (many-to-one, one-to-many, many-to-many and the
database-enforced one-to-one) are described in [docs/data-model.md](data-model.md).

## Sending the logs elsewhere

The activity list cannot be changed by the application, but it lives in the database the application runs on.
Name a sink and every entry, and every security event of the server log, is also sent to a place the
application cannot write to: `HEADLA_LOG_EXPORT_FILE` (an append-only file of JSON lines) or
`HEADLA_LOG_EXPORT_URL` with `HEADLA_LOG_EXPORT_SECRET` (a signed webhook). Entries arrive once and in order,
also after a restart, and the retention keeps an entry until it was sent. See
[docs/security/logging.md](security/logging.md).

## The server secret

`HEADLA_SECRET` (`openssl rand -hex 32`) keys everything Headla seals and signs. To replace it, start with
the new one as `HEADLA_SECRET` and the old one as `HEADLA_SECRET_PREVIOUS` (or both in a file,
`HEADLA_KEYRING_FILE`), run `headla secret rotate` once (it re-seals the SMTP password, the two-factor
secrets, the client secrets of the sign-in providers, the signing keys of the webhooks and the waiting messages in one transaction and logs it), then drop the old one. Nothing is lost
and nobody is signed out. See [docs/connections.md](connections.md).

## Behind a reverse proxy

Run Headla behind a proxy that ends TLS, and tell it which proxies to believe about the client
address: `HEADLA_TRUSTED_PROXIES=10.0.0.0/8,192.168.1.5` (addresses and CIDR ranges). The same proxies are
believed when they say the client used HTTPS (`X-Forwarded-Proto`), which is when HSTS is sent. A proxy that writes `Forwarded`
instead of the `X-Forwarded-` headers needs `HEADLA_PROXY_HEADER=forwarded`; Headla reads one of the two, never both. Without the list
all of these headers are ignored, so every client has the proxy's address. Every API
request is also limited per caller (600 reads and 120 writes a minute; `HEADLA_RATE_LIMIT` and
`HEADLA_RATE_LIMIT_WRITES` change them). Details are in [docs/auth-security.md](auth-security.md).

## Limits

[docs/limits.md](limits.md) lists the limits with the setting that changes each one and the answer a caller gets, and what costs the server most.

## Large lists

One answer holds at most 10,000 items, so that no request can fill the memory of the server; more are read page by page or with the export
([docs/queries.md](queries.md#paging)). `HEADLA_MAX_LIMIT` sets another number, a whole number above 0; anything else stops the start
with a message. The web admin asks for up to 200 items at once, and for all people and all roles, so do not set
it lower than 200 or than the number of your people.

## Files

Uploaded files are kept in the folder `HEADLA_FILES_DIR` (default `headla-files`, next to where the server runs); back it up with the
database. With `HEADLA_FILES_DRIVER=s3` they are kept in a bucket of an S3-compatible store (S3, MinIO, R2) instead, so several servers share them. `HEADLA_FILES_MAX_BYTES` (default 25 MiB) and `HEADLA_FILES_TYPES` (default pictures, video, audio, PDF, plain text and CSV) limit what may be uploaded.
Who may upload, read, change and remove is set in *Roles & permissions* on the collection `files`. Details are in [docs/files.md](files.md).

## Demo content (development only)

To try Headla with example content, start it with `--demo` (or `HEADLA_DEMO=1`):

```sh
cargo run -p headla -- --demo    # only into an empty project: no setup page
```

That adds the `articles`, `authors` and `site_settings` collections and three logins:
`admin@example.com` (superuser), `editor@example.com` (all content) and `author@example.com`
(own articles only). **Their passwords are random and different on every install.** They are made
when the demo content is added, meet the password policy, are stored only as hashes and are
**printed once in the terminal** that started the demo, so copy them from there:

```text
Demo logins (shown once, only their hashes are kept):
  administrator  admin@example.com    xxxxx-xxxxx-xxxxx-xxxxx
```

To choose a password of your own for all three, set `HEADLA_DEMO_PASSWORD` (it has to pass the
same policy, so 15 characters and nothing predictable):

```sh
HEADLA_DEMO_PASSWORD='a long sentence of your own' cargo run -p headla -- --demo
```

A demo listens on `127.0.0.1` only. With `--host 0.0.0.0` it refuses to start unless you add
`--demo-public`, because anyone who can reach the address could try the demo logins. The admin
shows a "Demo project" banner so nobody mistakes a demo for a real project. **Never use `--demo`
for a real project.** A project that already has a superuser never gets demo content, whatever
the flag says. When a `--demo` start was killed before the demo was finished, the next one refuses to
start, shows no logins and names the command that makes the demo again (`headla db reset --demo`, below).

During development, `HEADLA_DEV=1 cargo run -p headla -- db reset` drops and recreates the
database named in `DATABASE_URL`, empty (the setup page shows again), and
`HEADLA_DEV=1 cargo run -p headla -- db reset --demo` recreates it with the demo content. It
refuses without `HEADLA_DEV=1`. The self-test (`headla-check`) makes its own projects, with
and without demo content, and never touches yours; it uses a random demo password of its own for
each run. Against a server you started (`headla-check --url …`) it reads the password from
`HEADLA_DEMO_PASSWORD` (or the file in `HEADLA_DEMO_PASSWORD_FILE`), so start the server with the same one.

## Sign-in safety

Every wrong sign-in answers "Incorrect email or password." (401), whether the email has an
account or not, the password is wrong or the account is suspended, and takes the same time.
Too many wrong tries for an address or an email are slowed down with growing waits (a clear
"Too many attempts. Try again in N minutes." and `Retry-After`); the real reason of each failure
is in the server log and in the Activity page as `login_failed`. Details and the checklist
(OWASP ASVS) are in [`docs/auth-security.md`](auth-security.md).
People can also sign in with Google, Microsoft, GitHub or any OpenID provider an administrator turns on:
see [`docs/sign-in-providers.md`](sign-in-providers.md).

## Upgrades

After a release a change only adds: breaking changes belong in a major version, announced first with `Deprecation` and `Sunset` headers. [`docs/upgrades.md`](upgrades.md) holds the policy and the checks (an API compatibility gate, migrations that only add, and an upgrade test on the project of the last release).

## Backups

A backup is the database, the uploaded files and the server secret. [docs/backups.md](backups.md) says how to save them, how to restore
them on a new server, how to test that, and what is lost without the secret.

## Standards

[`docs/standards.md`](standards.md) lists the standard (with its exact edition) behind each area of
Headla: API errors, HTTP, passwords, sessions, tokens, two-factor codes, email, encryption, TLS, the queue,
logging, accessibility, Rust and the repository rules. [`docs/asvs.md`](asvs.md) judges each
requirement of the covered OWASP ASVS 5.0.0 chapters (met, partly met, not met, not applicable) with the
code and test that show it; every gap has a GitHub issue.

## Sessions and two-factor sign-in

**Your account** (`/admin/account`, click your name) lists where you are signed in (device, IP address, last active) with
"Sign out" per session and "Sign out everywhere", changes your password (the current one is asked for; every other
device is signed out) and sets up **two-factor sign-in** with an authenticator app (QR code, ten recovery codes shown
once). Administrators see and end anyone's sessions on the Sessions tab of a user, can require two-factor sign-in per role
and reset it for a lost device. New passwords need 15 characters (12 with two-factor sign-in) and must not be a common password or built from the project name or the person's own name; changing your email address asks for your password and confirms the new address first. See
[`docs/auth-security.md`](auth-security.md).

## API tokens for apps and scripts

In the admin open **API tokens**: give a token a name, a role and optionally the day it ends on
(the API takes an exact moment, `2027-12-31T23:59:59+06:30`). The secret (`hla_…`) is shown once and
only its SHA-256 digest is stored. Use it as `Authorization: Bearer hla_…`: the request runs with
that role's grants and row policies. The table shows each token's status and last use, and a token
can be revoked at once.

## Email

**Settings → Email** takes the SMTP server (host, port, security `none`, `STARTTLS` or `TLS`, user,
password, from address; the password is stored encrypted with a key derived from the server secret),
with a **Send test email** button. Administrators invite users by email (the person chooses their
own password from a one-time link), and **Forgot your password?** on the sign-in page sends a reset
link; a sign-in from a new browser sends a notice. Every message is a job of the queue, never sent
inside a request, with retries. For development, `HEADLA_MAIL=log` writes messages to the log and to
`target/mail-outbox`. See [`docs/email.md`](email.md).

## Encrypted connections

PostgreSQL: add `sslmode` (`disable`, `prefer`, `require`, `verify-ca`, `verify-full`) to
`DATABASE_URL` (another machine gets `verify-full` when there is none), and `DATABASE_CA_FILE` for a
private certificate authority. Redis: `rediss://`.
TLS is `rustls` (no OpenSSL) and trusts the operating system's certificate store. See
[`docs/connections.md`](connections.md).

## Security documentation

[`docs/security/`](security/README.md) holds what the OWASP ASVS asks to have written down: the classes of data and how each is protected, the logging inventory and the security events, every way to authenticate (and what to do when a second factor is lost), the session and access rules. Tests check that these pages match the code. Security events (a refused request, a bad token, a failed validation) go to the server log as structured events with no secret in them; `HEADLA_LOG_FORMAT=json` writes the log as JSON, and the activity list is append-only and kept 365 days (`HEADLA_ACTIVITY_RETENTION_DAYS`).

## Background jobs

Slow or retryable work runs as a job, not inside a request. Workers run inside `headla` by default;
`headla worker` runs only workers (no web server) and `headla --no-workers` only the web server. The
admin has a **Jobs** page (superusers by default) with queued, running, done, failed and cancelled jobs,
their payload, error and runs, and Retry and Cancel. Services publish events (`item.created`,
`user.updated`, …) after each commit; job handlers can subscribe. All of it is in
[`docs/jobs.md`](jobs.md).

## Web admin

The admin is a single-page app in the `admin/` crate (Dioxus, web target). The server's
`build.rs` (`crates/server`) compiles it to `wasm32-unknown-unknown`, runs `wasm-bindgen` as a library and embeds the
result in the server binary, which serves it at `/admin`. It uses the same REST API as
any other client.

- **First-run setup** on the same split-screen layout when the project has no superuser yet,
  with the password rules ticked off while you type.
- **Sign in** on a split-screen page: the form on one side, a full-height picture on the other
  (Headla's own navy space panel with the pulsar logo by default; hidden on narrow screens). Show/hide password,
  "Keep me signed in", light and dark mode. The session renews itself while you work.
- **Clean URLs** such as `/admin/content/articles/1` or `/admin/roles`: refresh, bookmarks,
  direct links and the browser's back and forward buttons all work. Detail pages have a
  "Back to …" link and clickable breadcrumbs.
- **Sidebar and Settings hub**: the sidebar holds the daily work: **Content** (the collections, under a heading that is a button with
  `aria-expanded`; Tab, then Enter or Space closes and opens it, and what is closed is remembered per user), **Files**
  (the media library, in a section of its own for the people who may read files), **Users** and **Activity**, and at the bottom, for people
  who may use any of it, one entry, **Settings**. The Settings hub lists the pages that set the project up, at its side, in
  groups: **Data and access** (Data model, Roles & permissions, Policies), **Developers** (API tokens, Webhooks), **Project** (Project settings,
  Sign-in providers) and **System** (Background jobs, Server status); an entry shows only when the person's role may use it, and a role with nothing there has no Settings entry. The pages keep
  their addresses (`/admin/users`, `/admin/jobs`, ...), so old links work; the list is a row above the page where the window is not wide enough for it
  beside. A collection has a **folder** and a **place** on its model page (`group` and `sort` in `meta`): collections with the same folder name are
  shown together under one heading in Content, and a lower place comes first; Files has its own section, so neither moves it. Collapsed to icons
  the sidebar shows every page without headings.
- **App layout**: the left sidebar collapses to icons (labels show as tooltips; on a phone it
  slides in over the page) and a right panel, closed until you press the preview button of a row (or Space on it) or open it, shows the context of the page: the selected row in
  a list, or the details, history and translations of an item. Both open and close from the
  header buttons or the `[` and `]` keys, and are remembered per user in the browser.
- **Lists**: content items, users, activity, roles, policies, members and the data model all use
  one data table: sort by clicking a header (the API does the sorting through `sort`), drag a
  header edge to resize, drag a header to reorder, pin or hide columns, pick the row height,
  select rows for bulk delete or CSV export, and move with the arrow keys. Column settings
  are remembered per user and per list.
- **Content**: each collection gets that table with search, filters (field, operator, value)
  and pagination (page, size, search, sort and filters stay in the address, so Back and a reload keep your place; `/` focuses the search; a relation column sorts by the name of the related item); click a row (or press Enter on it) to open the item, press the preview button at the end of the row (or Space) to see it
  in the right panel, or add a new item. A row is a real link, so Ctrl/Cmd-click and a middle click open it in a new tab. Single-item collections (like the demo's site settings) open straight
  into their form.
- **One header**: every page has the same header: title and description, a menu of
  secondary actions, and the main action as a "+" button (tooltip and accessible name such as
  "Create item").
- **Data model**: create collections, add, edit and remove fields (including relations),
  see which relations point where, and choose how items are labelled. Each collection has a
  Lucide icon (searchable, by category) and a colour, shown in the sidebar, the page header and
  relation fields. The icon set is under the ISC licence (`/admin/lucide/LICENSE.txt`).
- **Users**: each person has a page of their own (`/admin/users/{id}`) with Profile, Roles,
  Sessions and Activity tabs: details, roles, status and the devices the person is signed in on.
- **Roles & permissions**: a role page with the tabs Members, Permissions, Two-factor and Details.
  Permissions has an "In plain words" box that says what the role may do, and one Access table:
  collections by See, Add, Edit and Delete, each cell No, All, Some or Blocked. Some opens a side panel with three questions: which items (all, their own, or a
  rule), which fields, and what may be saved; the answers are the grant, its columns and one row
  policy (USING and CHECK, enforced by PostgreSQL).
- **Policies** (for a person who may manage roles): a named set of permissions that roles can use. The list shows
  each policy with its description and how many roles use it; a policy opens on a page with the same Access
  table a role has, and Rename and Delete in its menu. A policy a role still uses can't be deleted: the
  answer names the roles, and the policy has to be detached from them first.
- **Activity**: filter by action, collection, person and day; click an entry to see in the
  right panel who made the change, when, from where, the request, a link to the item and the
  changed fields before and after (cut down to the columns you may read).
- **Settings**: a list of sections (Project, Security, Email, Files, Sign-in, API examples) with a line
  of help for each setting, a Public badge on the settings anyone may read, and one save bar that
  appears only while something is changed. Project has the name, the default language and the
  default time zone; Security the password rules, the check for leaked passwords, the session limits and the account lock; Files whether the
  camera data of photos is kept; Sign-in a custom picture (any http(s) URL or a path on the server) and its side, with a preview.
- **Server status**: whether PostgreSQL, Redis and the background jobs work. The text size and the theme are on Your account.

### Project settings

Every project setting lives in one row of the `headla_settings` table and is read and changed
through one endpoint, `/settings`:

| Setting | Who may read it |
|---|---|
| `project_name`, `default_language`, `default_time_zone`, `signin_image_url`, `signin_image_side` | everyone, also signed out (the sign-in page needs them) |
| `password_min_length`, `check_breached_passwords`, `two_factor_offer_closed`, `session_idle_hours`, `session_absolute_days`, `session_unremembered_hours`, `account_lock_failures`, `account_lock_minutes`, `keep_camera_data`, `smtp_host`, `smtp_port`, `smtp_security`, `smtp_username`, `smtp_password_set`, `mail_from` | those with a `select` grant on `headla:settings` |

`PATCH /settings` needs an `update` grant on `headla:settings`. A grant's column list narrows
both reading and changing. Only an administrator changes the mail settings, and nobody reads the mail password back. A bad value is refused field by field (see [Errors](#errors)).
The `site_settings` collection of the demo is example content only: an ordinary collection
that shows a single-item collection, not part of Headla's own settings.

### API reference

[docs/reference/api.md](reference/api.md) lists every route of the API with its parameters, its answers, its errors and an example of a request.
[docs/queries.md](queries.md) explains filters, sorting, fields, aggregates and paging.

### Errors

Every API error is a [problem details](https://www.rfc-editor.org/rfc/rfc9457) document
(`application/problem+json`) with `type`, `title`, `status`, `detail`, `instance`, a stable
`code` and a field-level `errors` list. Each problem type is described in
[docs/problems.md](problems.md).

The look takes inspiration from the [Mantine](https://mantine.dev) UI library (MIT):
a header bar with one sidebar, the font of the system, cards, cornflower blue as the accent on white or space navy, and a dark
mode that follows the system setting.
Headla does not include Mantine code; the styles are its own.

## Access control

Headla follows the PostgreSQL security model: roles, grants and row-level security.
[docs/permissions.md](permissions.md) is the guide: what wins, and recipes such as "authors edit only their own posts".
[docs/reference/access-rules.md](reference/access-rules.md) lists every operator and every variable a rule can use, each with an example.

| Table | Holds |
|---|---|
| `headla_roles` | `id`, `name`, `description`, `is_superuser`, `based_on` (the role it is based on), `kind` (`role`, or `policy` for an access policy) |
| `headla_user_roles` | which users hold which roles (several per user) |
| `headla_role_policies` | which access policies are attached to which roles (a policy can be attached to many) |
| `headla_grants` | role (or access policy) × collection (or `headla:schema`, `headla:users`, `headla:roles`, `headla:activity`, `headla:settings`, `headla:tokens`, `headla:webhooks`, `headla:jobs`) × privilege → `allow` / `deny`, optional `columns` and `presets` (values the server fills in on create and update) |
| `headla_row_policies` | role (or access policy) × collection × privilege → `using_expr` (rows visible or affected) and `check_expr` (rows written) |

- Requests without a token use the built-in role **`anon`**; signed-in users always have
  **`authenticated`** plus their own roles. The built-in Administrator role is the only superuser role and bypasses
  every rule; superuser is not a setting of other roles, and the last active administrator cannot be removed.
- **casbin** decides whether a role set may use a privilege on a collection or system area;
  a deny from any role beats every allow.
- **Row-level security** decides which rows: every collection table has RLS enabled and
  Headla generates `CREATE POLICY` statements from the grants and row policies (denies become
  restrictive policies). Each request runs in a transaction with `SET LOCAL ROLE headla_anon` or
  `headla_authenticated` (non-superuser database roles) and
  `set_config('request.jwt.claims', …)`.
- Policy expressions use the API's filter JSON. Values can call `auth.uid()`, `auth.role()`,
  `auth.roles()` (from the `auth` schema), `now()` and `today`. `auth.roles()` is the caller's own roles and
  every role these are based on (inherited roles), and the ids of the access policies attached to any of them; every caller also holds the public role's read grants (only those),
  without the public role being one of its roles:

  ```json
  {"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}
  ```

  `auth.uid` is the id of the signed-in person, a UUID: compare it with a text field, a UUID field or a link to a collection whose
  items have UUID or text keys. `auth.role` is not an id but a word, `authenticated` for a signed-in person and `anon` for any other
  caller (an API token too): compare it with a text field. On any other field (a number, a date, a yes/no, JSON or a link to items with number
  keys, and for `auth.role` also a UUID) the comparison, range and list operators refuse them, so such a rule cannot be saved. For the roles a person
  has, use `auth.roles` with `_in`.

  `auth.person` is a field of the signed-in person, named by `field`: `email`, `first_name` or `last_name`, and no other:

  ```json
  {"contact_email": {"_eq": {"_fn": "auth.person", "field": "email"}}}
  ```

  It is read from the account with every request (`auth.me('email')` in the policy), so a changed email counts from the next one.
  When nobody is signed in, the caller is an API token or the field is empty, there is no value and the comparison is false, with
  `_neq`, `_not_in` and the other negations too. Use it on a text field, with any operator that compares with a value; on a number, a date, a yes/no,
  a UUID or a JSON field the comparison, range and list operators refuse it, so such a rule cannot be saved. The text operators (such as `_contains`)
  compare the text of any field.

  **A name protects nothing.** Every signed-in person can change their own first and last name at any time, without a check, and two people can
  have the same name, so anyone can meet a rule on `first_name` or `last_name` at will. A rule that protects something compares the email.

  `today` is the first moment of today in the project's default time zone (Settings; UTC when the project has none), whatever
  the time zone of the person who asks. `offset` moves it by whole days: `"-1d"` is the start of yesterday, `"+7d"` the start of
  the day a week from now. On a day whose midnight comes twice, because the clock goes back from 01:00 to 00:00, the first one
  counts. A change of the project's time zone counts from the next request. This rule shows only events that start
  today or later:

  ```json
  {"starts_at": {"_gte": {"_fn": "today"}}}
  ```

  and this one also those of yesterday:

  ```json
  {"starts_at": {"_gte": {"_fn": "today", "offset": "-1d"}}}
  ```

  `now` is the moment of the request. `offset` moves it by minutes (`m`), hours (`h`) or days of 24 hours (`d`): a sign, 1 to 5
  digits and one unit, such as `"-7d"`, `"+2h"` or `"30m"`. As a rule for `update`, this lets an author change their own articles only
  in the first 7 days after they were made:

  ```json
  {"_and": [
    {"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}},
    {"date_created": {"_gte": {"_fn": "now", "offset": "-7d"}}}
  ]}
  ```

  Keep both conditions in one rule. Rules of one role add up: a second rule that holds only the date condition, beside a rule for
  the author's own articles, limits nothing and lets every author change anyone's articles of the last 7 days.

- **Column grants** remove other columns from reads and reject writes or filters that use them. A grant to add or change people
  can name fields too, so a help desk changes names and the status and not the roles or the password.
- **Presets** fill in fields of an item that a request leaves out. A grant that allows `insert` or `update` on a collection can hold
  them (`presets` of `POST /permissions`): a field and a fixed value, `{"_fn": "auth.uid"}` (the signed-in person) or
  `{"_fn": "now"}` (the time of the write). Every article that an author creates then starts as a draft:

  ```json
  {"role": "author", "collection": "articles", "privilege": "insert", "columns": ["title", "body"], "presets": {"status": "draft"}}
  ```

  A write is checked in this order: first the column grants, which look only at the fields the request sent; then the presets fill in the
  fields it left out; then the row policies judge the filled item. So a preset may fill in a field the role may not write (sending that field is
  still refused), it never replaces a value that was sent, and it carries no item past a row policy. When several grants of a
  person name one field, the one with the lowest id counts. Administrators get no presets.

  A wrong preset is refused with `400` when the grant is saved, in this order: the grant is a deny; the privilege is not `insert` or
  `update`; the grant is on a system area; there are more than 50 presets; then for each preset: the field does not exist; it is the key, is filled in or worked
  out by Headla, or has no column of its own; the fixed value does not pass the check of that field; the variable is not one of
  the two; the public role names the signed-in person; the variable does not fit the type of the field; `now` lies outside the earliest and latest
  time the field allows (not checked for a time of day, whose limits depend on the hour of each write). A link takes `auth.uid` only when the linked items have the ids of people as their keys (for example a `profiles`
  collection with UUID keys, one item for each person with the id of that person): Headla can't know this when the grant is saved, and with
  other keys every write that uses the preset is refused as an unknown reference. A request that leaves `presets` out keeps those the grant has, `null` or `{}`
  takes them away, and so does changing the grant to a deny. Deleting a field takes its presets away, and its name out of the column lists. `GET /permissions` shows someone who does not manage roles only the presets
  of fields they may read.
- Grants and policies are cached with the schema; a change reloads the casbin enforcer and a
  Redis message tells other instances to reload. Read caches are keyed by the caller's roles, inherited ones and access policies included.
  A read whose filter, or a row policy it can meet, names `now` or `today` is never cached: its rows change with the time alone.

The connecting PostgreSQL user must be able to create roles once (`headla_anon`,
`headla_authenticated` and `headla_retention`) and own the content tables.

The API: `/roles`, `/access-policies`, `/permissions` (grants), `/policies` (row policies), and `roles` on `/users`.

### A role based on another role

A role can be based on one other role: its members, and its API tokens, then also have the grants, column lists and row policies of
that role, of the role that one is based on, and so on. Allows add up and a deny on any of them wins. It works one way: the members of
the base gain nothing. The limits of the base come along too: when it requires two-factor sign-in, or is limited to networks, that
binds the members of the role based on it. Its name and its switch "May use the admin" are not taken over.

`POST /roles` and `PATCH /roles/{id}` take `based_on`, the id or key of the base; `null` clears it, and a change that leaves it out
keeps it. `GET /roles` shows the id of the base, and leaves the field out when there is none. A change counts from the next request on.

```json
{"name": "Lead author", "based_on": "author"}
```

Setting or clearing a base needs `update` on `headla:roles`, as a grant does, also while making a role. Refused with `400`: the role
itself, a base that is already based on the role (a loop), a role that does not exist, and a base that is, or is given to, the public
role, the signed-in role or the Administrator role. A base that requires two-factor sign-in is refused with `409` for a role you hold
yourself until you have set it up. A role that others are based on cannot be deleted: the `409` names them.

### Access policies

An access policy is a named, reusable set of permissions: an `id`, a `name` and a `description`. It has no members and no
settings, and it is never an administrator. It holds permissions like a role: allows, denies, column lists and row policies. On its
own it gives nobody anything and refuses nobody anything, whatever it holds.

Attached to a role, it counts for every member of the role, for the role's API tokens and for the members of every role based on that
role: allows add up, column lists join, and a deny in any attached policy wins over every allow. One policy can be attached to many
roles, and a change to it reaches all of them with the next request. The `anon` and `authenticated` roles and the Administrator role take
no policy.

Two requests attach a policy to a role and detach it. Both need `update` on `headla:roles`, take no body and may be repeated safely:

```http
PUT    /roles/{id}/access-policies/{policy}
DELETE /roles/{id}/access-policies/{policy}
```

`{id}` is the id or key of the role, `{policy}` the id of the policy. `PUT` answers the role, `DELETE` answers `204`. They answer `404` when
there is no such role or no such policy, and `422` for a role that takes none. `GET /roles` lists the ids of the policies of each role as
`access_policies`, and `GET /access-policies` lists the ids of the roles that have each policy as `roles`. The activity log keeps every
change as an entry of the role, with the id and name of the policy.

`GET` and `POST /access-policies`, and `GET`, `PATCH` and `DELETE /access-policies/{id}`, each need the matching privilege on
`headla:roles`. A policy is not a role: the role routes do not find it and it cannot be given to a person. Roles and policies
share their names, so a name is used once. Row policies are something else: they say which rows a role sees, at `/policies`.

To give a policy a permission, send its id as the `role` of `POST /permissions` or `POST /policies`; the answers show it under the
same name. `GET /permissions?role=<id>` and `GET /policies?role=<id>` list what one role or access policy holds. Removing a policy
removes its permissions. A policy that is attached to a role cannot be deleted, because a deny in it would silently stop to count: the
`409` names the roles. Detach it from them first.

## Project layout

Headla is a Cargo workspace, layered Controller → Service → Repository and split by resource:

| Crate | Folder | Holds |
|---|---|---|
| `headla-core` | `crates/core` | models, the API error, item queries, validation (no database or network) |
| `headla-access` | `crates/access` | the permission engine: casbin grants, column grants, rule checks |
| `headla-cache` | `crates/cache` | the Redis cache |
| `headla-events` | `crates/events` | the internal event bus: services publish domain events, subscribers listen |
| `headla-jobs` | `crates/jobs` | background jobs on apalis: typed jobs, retries, the failed list, cron, workers |
| `headla-mail` | `crates/mail` | email: SMTP and log transports (lettre, rustls), templates, the outbox that queues messages as jobs |
| `headla-net` | `crates/net` | the one outbound HTTPS client, the plaintext allow-list and HMAC signing of deliveries |
| `headla-wire` | `crates/wire` | the typed requests and answers of the API, shared by the server and the admin (serde only) |
| `headla-secrets` | `crates/secrets` | the keyring of the server secret and sealing text with a key derived from it (AES-256-GCM) |
| `headla-db` | `crates/db` | one repository per resource (SQL via sea-query and sqlx), row-level security, migrations |
| `headla-services` | `crates/services` | `ItemService`, `UserService`, `RoleService`, `AuthService`, `SchemaService`, `SettingsService`, `ActivityService`, `JobService` |
| `headla-api` | `crates/api` | axum controllers per resource, extractors, middleware, DTOs |
| `headla` | `crates/server` | the binary: CLI, configuration, wiring, the embedded admin |
| `headla-check` | `crates/check` | the self-test runner (kept out of the production binary) |
| `headla-admin` | `admin` | the web admin |

[ARCHITECTURE.md](../ARCHITECTURE.md) explains the layer rules, the size rules and where the tests are;
[CONTRIBUTING.md](../CONTRIBUTING.md) has the engineering rules. CI runs on every push and pull request.

## Checks

```sh
cargo test --workspace                               # unit, property and integration tests (PostgreSQL and Redis)
cargo run -p headla-check -- self-test.json          # API, PostgreSQL, Redis, access control and the web admin
cargo run -p headla-check -- --screenshot admin.png  # picture of the signed-in admin
HEADLA_SCREENSHOT_PAGE=login HEADLA_SCREENSHOT_THEME=dark HEADLA_SCREENSHOT_SIZE=390x844 \
  cargo run -p headla-check -- --screenshot signin.png   # the sign-in page, dark mode, phone width
cargo run -p headla-check -- --url http://127.0.0.1:8800 self-test.json   # against a running server
crates/check/repeat-self-test.sh 20                  # the self-test 20 times in a row: "passed X of 20"
```

In-process runs use a throw-away PostgreSQL schema and Redis key prefix that are removed
afterwards. Against a URL, the browser and API steps run; the storage, access and cache steps
need the in-process server and are skipped (the report says so). `headla --self-test` and
`headla --screenshot` run the `headla-check` binary next to `headla` when it is built.
The admin is driven in **headless** Chromium, and its sign-in session also in WebKit, never in a visible window. Set
`HEADLA_CHROMIUM` to the Chromium executable to use. Without it the newest Playwright build in the cache of the
current user (`~/Library/Caches/ms-playwright` or `~/.cache/ms-playwright`), then a `chromium` on the `PATH`, is used
(`crates/check/src/driver/find.rs`).

The step `webkit-session` signs in with WebKitGTK, because WebKit keeps cookies by other rules than Chromium. It runs in the
full in-process self-test, needs Linux, and **fails** when a program is missing. On Debian and Ubuntu install them with
`sudo apt-get install webkit2gtk-driver xvfb`:

- `WebKitWebDriver`, from the `PATH`. `HEADLA_WEBKIT_DRIVER` names another one. The driver of Safari is refused, because it
  opens a window on the desktop.
- `MiniBrowser`, from the WebKitGTK folder of the distribution. `HEADLA_WEBKIT` names another one.
- `xvfb-run`, from the `PATH`: it gives the browser a display in memory.

The report (`self-test.json`) has the time of
every step (`ms`) and names the slowest ones in its notes; no step waits for a fixed time, each waits
for a condition with a timeout (`crates/check/src/wait.rs`). A test that fails one run in five
hides real failures, so `crates/check/repeat-self-test.sh [N]` runs the whole self-test `N` times
(20 by default), prints the failing steps of each run that failed and ends with the pass count.
