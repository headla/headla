# Architecture

Headla is layered **Controller → Service → Repository**, split by resource and written with structs, traits and
composition. The web admin is a separate app that shares the vocabulary of the server. This text describes the code as
it is. Whoever writes new code reads it with [CONTRIBUTING.md](CONTRIBUTING.md) (how work flows and what must pass) and
[docs/builder-prompt.md](docs/builder-prompt.md) (the same rules in the short form that drives a prompt). The tests of
`crates/arch` hold all three to the code, and `crates/arch/tests/docs_agree.rs` holds them to each other; a rule that no
test checks is not yet a rule.

## The map

```
crates/
  core/      headla-core      the shared vocabulary, one folder per domain: models, rules, errors, specs of the
                              registries, item queries, validation; also compiled into the admin
  access/    headla-access    permission engine: casbin grants (deny beats allow), column grants, presets, row-policy rules
  cache/     headla-cache     Redis client, generation-numbered keys, invalidation, pub/sub
  events/    headla-events    the internal event bus: services publish domain events after a commit
  jobs/      headla-jobs      background jobs on apalis + PostgreSQL: Job, Registry, Queue, retries, cron, Workers, Rules
  mail/      headla-mail      email: Mailer, transports, templates (a registry), the mark (a PNG), SendMail job, the Outbox
  net/       headla-net       the one outbound HTTPS client (`Client`), the plaintext allow-list, HMAC signing
  secrets/   headla-secrets   `Keyring` (current and previous keys of the server secret) and `SecretBox` (AES-256-GCM; `VERSIONS` lists the versions of the sealed format)
  db/        headla-db        repositories/<domain>, query/ (filter JSON to sea-query, operators and types),
                              rls/, ddl.rs, migrations runner, `db reset`
  services/  headla-services  the business rules, one folder per domain, plus shared/ and testing/ (fakes)
  api/       headla-api       <domain>/ (mod.rs routes, handlers, dto) and http/ (extractors, middleware, problem
                              details, OpenAPI)
  wire/      headla-wire      serde-only request and answer shapes shared by `api` and the admin
  server/    headla           the binary: CLI, config, wiring, serve, TLS, `secret rotate`, `db reset`, the
                              embedded admin (build.rs builds it for wasm32)
  check/     headla-check     the self-test, screenshot and benchmark runner (not in the production binary)
  testkit/   headla-testkit   integration-test support: a throwaway schema and cache prefix per test
  registry-build/             a build helper (std only) that generates the module list of a registry folder
  testroot/   headla-testroot the folder of the crate under test, read when the test runs (std only; every test uses it)
  arch/      headla-arch      the architecture tests (no product code)
admin/                        the Dioxus web admin (see "Admin layers")
migrations/0001_initial.sql   the first migration; each later one is a file of its own, never an edit
changelog.d/                  one file per change (`<issue>-<slug>.<section>.md`), put into `CHANGELOG.md` at a release, so two branches never edit the same lines
deploy/                       the container image of a release (`deploy/Dockerfile`, built by `.github/workflows/release.yml`)
docs/                         one page per topic; docs/reference/ is generated from the registries and the OpenAPI document
```

The top-level `.gitattributes` merges `crates/arch/baselines/duplication.txt` with `merge=union`, so two branches that both
change the duplication baseline never stop on a conflict; the arch tests then name a stale line or a wrong total (#825).
`cargo run -p headla-arch --bin fix-duplication-baseline` sets such a merge right in one run: one total, no stale line,
sorted; it never adds a line or raises the total (#842).

The top-level `TRADEMARKS.md` says what the name and the logo may be used for; `LICENSE.md` covers the code only.

Dependencies point inward only: `server → api → services → access, db, cache, events, jobs, mail, secrets, net → core`;
`api → wire → core`; `mail → jobs → events → core`; `check → server`; `admin → core, wire` (default features off, so
no server dependencies). `check` names the crates below the server through `headla::libs`.

## Layer rules

- **Controller** (`crates/api/src/<domain>/handlers`): HTTP only. Typed extractors (`State`, `Path`, `JsonBody<T>`,
  `ItemQuery`, `Auth` for the caller), one service call, a DTO back. No business logic, no SQL (`api` names no `sqlx`,
  `sea_query` or `headla_db`).
- **Service** (`crates/services/src/<domain>`): every business rule: validation, permission checks through
  `headla-access`, cache invalidation, which activity entry to write. No HTTP types. The database is reached only
  through the repository traits, so services are unit-tested with in-memory fakes (`services/src/testing`). Shared
  behaviour lives in the `CrudService` trait.
- **Repository** (`crates/db/src/repositories/<domain>`): SQL only, through sea-query or bound parameters. Item reads
  and writes run in the request's database role so row-level security applies. Each write and its activity entry
  commit together; for an item the entry also keeps the changed fields before and after. Who may see those values is
  decided when the log is read (`services/src/activity`): the collection's `select` grant and column grants apply, and
  row policies withhold them. The API runs each request in `in_request` (`crates/db/src/request_time.rs`), so PostgreSQL ends a
  statement of it at the time limit, a wait for a lock too: a connection gets the limit of the work that takes it from the pool (`in_time`).
  A caller who is not signed in has a few connections of their own and a shorter limit (`db/src/visitors.rs`, issue #1861): `Db::pool` is
  used like one pool and gives each statement a connection of its caller, whom the API names with `caller_is`; a task (`tokio::spawn`) says it again with `for_same_caller`, or with `for_caller` when no request runs.
  Signing in has two connections of its own (issue #1924): `api/src/http/middleware/visitors.rs` lists its routes.
  A change of the data model begins with `Db::begin_model_change` and has no limit, and what it reads of a whole collection first runs in
  `at_own_pace`; an export reads in `in_long_read`, where only the wait for a lock has one, and in one of a few turns of the server
  (`services/src/items/export/turns.rs`, issue #1583), which it takes after every check that needs no rows. The rebuild of the row policies
  after a change of the permissions is a task of its own without a limit; those of a server share one connection (`rls/rebuilds.rs`, issue #1680).
  A service saves such a change with `save_with_policies` (`services/src/shared/saved.rs`, issue #1844): the save, the cache and the rebuild are
  one task that the request waits for and does not own, so a client that goes away never leaves a saved change without its policies
  (`crates/arch/tests/rebuilds.rs`). A change of who may do what that needs no rebuild (the settings of a role, its access policies, the
  roles and status of a person) is saved with `save_permissions` of the same file, in the same way without the rebuild (issue #1872).
  The same test refuses a function that saves the roles or the status of a person without one of the two (issue #1917).
  A change of the tables, grants or row policies begins with `Db::begin_in_turn`, which waits for the turn of the server before it takes a
  connection (`rls/turns.rs`); it ends its transaction before it asks for a rebuild or another turn.
- **Core** (`crates/core`): no async runtime, no database, no process environment. `db` depends on `core` only. A file only Headla's own
  account may read (an uploaded file, a logged email) is written by its one function `files::private::write` (server only, issue #1619).
- **Errors**: every layer returns the one `ApiError` of `headla-core`; `crates/api/src/http/problem.rs` is the only
  place that turns it into a problem details answer (`application/problem+json`). Only the public message leaves the
  server; causes (SQL, internals) go to the log. The types are listed in [docs/problems.md](docs/problems.md), and a
  test keeps that list complete.
- **Terminal output**: the server prints through `say` and `warn` of `crates/server/src/output.rs`, which ignore a closed output;
  `println!` would panic there and end a start half-way. Clippy refuses the macros in that crate (#1813).
- **Configuration**: every environment variable of the server is read in `crates/server/src/config/`
  (`Config::from_env`, and `vars/` for the secret, the log export, the log format, the breach-check address, the
  activity retention and `HEADLA_DEV`). `vars/` has one file per domain (`activity.rs`, `auth.rs`, …); the server's build
  script names the public items of every file there (`headla_registry_build::modules`), so a new variable edits no
  `mod` line or `pub use` list (#297). A variable that holds a secret is read with `secret("NAME")` instead of `var("NAME")`, or
  declared with the `secret` of its registry (storage drivers, log sinks): it then has the form `NAME_FILE` without another edit, and
  `crates/arch/tests/env_table.rs` fails for one that is named like a secret and not marked (#1502). A variable that is not marked and whose value the `Debug` of `Config`
  does not show needs a line in `NO_SECRET` of `config/secret_tests.rs` that says why it holds no secret; a test fails without it (#1785). Other places that may read the environment: build scripts, integration tests,
  `testkit`, `testroot` (the folder of the crate under test), and `crates/check/src/env.rs` for the self-test runner.
  `crates/arch/tests/layers.rs` fails for any other.
- **Settings**: one row of `headla_settings` holds every project setting. `Settings` and `SettingsPatch` (typed,
  validated field by field) are in `headla-core`; `SettingsService` decides who reads what (public fields for everyone,
  the rest by grant and column) and who may change what; `/settings` is the only endpoint. A save goes through
  `SettingsRepository::update`, which locks the row and hands the stored settings to the change, so a save at the same moment stays (#1889).
- **Sign-in, setup, sessions and API tokens** are described in [docs/auth-security.md](docs/auth-security.md). Signing in with a
  provider (Google, Microsoft, GitHub, any OpenID provider) is described in [docs/sign-in-providers.md](docs/sign-in-providers.md): a
  provider is a sign-in method (`services/src/auth/methods/<id>.rs` with a `Preset`, and `admin/src/features/auth/methods/<id>/`), the
  flow, the linking rules (`core/src/auth/identity.rs`) and the tickets are shared in `services/src/auth/providers/`, and `testkit`
  has a fake provider that the integration tests and the browser self-test sign in through.
  `services/src/auth/engine.rs` owns every sign-in rule once (the flood guard, the one answer to every failure and the
  record of why, the second factor after a method that does not cover it, the new-device notice, the session). A sign-in
  method (`auth/methods/<id>.rs`) only proves who someone is and never decides what it allows. `AuthService` turns a JWT
  or an `hla_` API token into a `Caller`; `SessionService` lists and ends sessions; `TwoFactorService`
  (`auth/twofactor`) runs setup, recovery codes and the administrator reset; `SetupService` runs the first-run setup
  behind the API gate in `crates/api/src/http/middleware/gate.rs`; `ApiTokenService` makes, lists and revokes tokens.
  The `Auth` extractor refuses a caller whose role requires two-factor sign-in and who has not set it up. The password
  rules, the rate-limit policy and the token rules are pure code in `headla-core`.
- **Renaming a key** is described in [docs/data-model.md](docs/data-model.md). What follows a rename, what it touches and how an
  old key is read are pure code in `core/src/model/` (`rename.rs` with `rename/`, `aliases.rs`); `PgSchemaRepository::rename`
  (`db/src/repositories/model/rename.rs`) does it in one transaction and makes the row-level security policies again from the
  model as it is after; `SchemaService::rename` checks and then clears the cache and reloads the permissions. The old keys are
  read before routing, in `crates/api/src/http/middleware/alias.rs` (the path decides the route), and only for the collection
  routes and for a caller who may use what the old key names (`Access::may_name`, issue #1429). A test holds the database and the
  pure code together (`crates/services/tests/rename.rs`).
- **System collections** (issue #1378) are described in [docs/data-model.md](docs/data-model.md#system-collections). `core/src/model/system.rs` is the
  one list of them, each with its route: `/collections` marks them by it, `/items` refuses them by it (`api/src/items/system.rs`, before any
  handler runs), the names a project's collection cannot take come from it, and the admin reads the items of a relation to one through its
  route. A collection of the data model with a name of the list that is not `files` is the project's, from before the name was reserved: it has to be renamed
  (`must_be_renamed`). The draft and the schedules of a file are the handlers of an item's (`items/revisions.rs`, `waiting`), mounted under `/files/{id}`. A new table is named there or in `crates/arch/tests/system_tables.rs`, which fails for one that is in neither.
- **Themes** are described in [docs/themes.md](docs/themes.md). The colour maths, the contrast check and the custom theme are pure
  code in `core/src/users/theme/` (the built-in tokens are read from the stylesheet's token files, the one place they are written),
  so the server checks a custom theme with the code the admin shows it with. The preferences are one row for each person
  (`headla_user_preferences`), read and saved through `UserService` for the signed-in person only. In the admin, `platform/theme.rs`
  sets the attributes and properties on the root, `theme/apply.rs` turns a choice into them, `assets/theme-init.js` sets them before
  the first paint, and the feature `users` has the appearance card and the editor.
- **Background jobs and events** are in [docs/jobs.md](docs/jobs.md). `ItemService` and `UserService` publish an event
  on the `EventBus` after the commit (never before, never for a refused write) and do nothing slow; the bus is for work
  that may be lost. Work a change must cause (a message, a job started by an event) is added to the change's `Audit` and
  written to the `headla_outbox` table by the same commit (`db::tx`); `headla-jobs` has the relay that moves those rows
  to the queue at least once, turns event rows into jobs (`Rules`) and runs the jobs. The outbox ports (`OutboxStore`,
  `OutboxEvent`, `Processed`, `Claim`) are in `core/src/jobs/outbox.rs`. A panicking handler is a failed job, not a
  dead worker. `JobService` (Jobs page and `/jobs`) only reads the queue and retries or cancels a job.
  *Why apalis:* it is maintained, MIT/Apache, has a PostgreSQL backend (`FOR UPDATE SKIP LOCKED`), a retry layer,
  heartbeats that return the jobs of a dead worker, idempotency keys and cron ticks, so no queue logic is hand-written.
  Two things it does not do: retry and cancel from an admin (two guarded `UPDATE`s in `PgJobRepository`) and a wait
  between retries that survives a restart. Its schema (`apalis` schema, shared by every Headla schema in a database) is
  copied into `migrations/0001_initial.sql` from the pinned version, guarded by a test; the library gets its own pool
  (`Db::queue_pool`), and each project its own queue name (`headla:<schema>`).
- **Webhooks** are in [docs/webhooks.md](docs/webhooks.md), the first part of the automations domain (`core/src/automations/`,
  `db/src/repositories/automations/`, `services/src/automations/`, `api/src/automations/`, `admin/src/features/automations/`). An item
  event is written to the outbox with its change (`Context::start_jobs_on`, called by `start`); the relay turns it into a
  `webhooks.dispatch` job (`automations::rules`), which queues one `webhooks.deliver` job for each webhook that listens. The signing key is
  sealed with the keyring (purpose `webhook-secret`, part of `secret rotate`). What a delivery does is an action, a registry entry in
  `services/src/automations/actions/<id>.rs` (`webhook` is the first), so later automation actions are new files.
- **Email, invites and recovery** are in [docs/email.md](docs/email.md). Services never send: they put an
  `OutgoingMail` in the `Outbox` (`headla-mail`), whose implementation seals it and adds a `mail.send` row to the audit
  of the change that causes it, so the change and its message are one transaction; a worker sends it with retries and
  never delays a request. A message has a stable id (its `Message-ID`) that is recorded when it is sent, so a job that
  runs twice sends once. `OneTime` (`services/src/auth/onetime`) makes and takes the hashed single-use links. SMTP
  settings are columns of `headla_settings`, private by column permission, the password sealed with the purpose
  "smtp-password". The mailer reads the saved settings for each message, so a change needs no restart.
- **Encrypted connections** are in [docs/connections.md](docs/connections.md): every TLS connection (the listener,
  `sqlx`, `redis`, SMTP and outgoing HTTPS) uses `rustls` with the one `aws-lc-rs` provider, which offers the hybrid
  post-quantum group X25519MLKEM768 first, and the system roots; `crates/arch/tests/tls_provider.rs` and the `ring` ban
  in `deny.toml` fail when the `ring` provider comes back; the `sslmode` and `DATABASE_CA_FILE` options are read in
  `crates/db/src/address.rs` and `pool.rs` and also used by the job queue's pool. Every key and algorithm has its row in
  [docs/security/cryptography.md](docs/security/cryptography.md) (`crates/arch/tests/cryptography.rs`).
- **Build flags**: no config, manifest, CI job or build script sets a CPU feature or a compiler flag (`target-cpu`,
  `target-feature`, `curve25519_dalek_backend`, `RUSTFLAGS`), because RUSTSEC-2026-0620 hits only the AVX-512 backend of
  `curve25519-dalek`. `crates/arch/tests/build_flags.rs` holds it over the real tree (`crates/arch/src/build_flags.rs`).
  The one linker option is `/Brepro` for the MSVC target, set by `crates/server/build.rs`, so two builds of one commit give the
  same `headla.exe` (`crates/arch/tests/release_publish.rs`, issue #1100).
- **Outbound calls**: every call to another machine goes through `headla-net`'s `Client`
  (`crates/arch/tests/net.rs` fails for a second HTTPS connector, and for a place that opens a connection
  or listens for one and has no row in "Every connection" of [docs/connections.md](docs/connections.md), issue #1508; a file with more
  than one such place has their number in its row, issue #1769). The breached-password check
  (`server/src/pwned.rs`) and the webhook sink use it. Its resolver drops the addresses that are never called
  (`headla_core::net::outbound`). A client is made for the hosts it may call (`headla_core::net::hosts`): the list of `HEADLA_OUTBOUND_HOSTS`
  (`Context::hosts`), or only the host that the operator named in a variable of its own (the log export, a files store); the mailer and
  the services that save an address ask the same list. The check of a webhook's address and the connection to the mail server (`mail/src/transports/smtp.rs`, the
  one that is no HTTPS) ask the same rule.
- **The log export** is in `services/src/activity/export/` (the exporter in `run.rs`, the queue of security events in
  `events.rs`, one module per sink in `sinks/`). It reaches the database through the `ExportRepository` trait of
  `headla-db`; `server/src/export/` keeps the `tracing` layer that fills the event queue, and `start`.
- **Dates, times and numbers**: `core/src/time/` (`civil.rs`, `stamp.rs`, `zone.rs`) is the one place that reads a
  timestamp, computes a civil date and writes ISO 8601 / RFC 3339; the server, the exports and the admin all call it
  (`crates/arch/tests/time.rs` fails for a copy of the maths). The clock and the zone of the browser are
  `admin/src/platform/time.rs`; what is written in the reader's language is `admin/src/i18n/` (`dates.rs`,
  `numbers.rs`). Both take the `FormatEnv` of `core::presentation` (language, time zone, "now"). The zone is the person's
  (`time_zone` of `PATCH /users/me/preferences`), else the project's `default_time_zone`, else the browser's (`i18n/zone.rs`, issue
  #109); the browser writes each instant's clock in it, and `Zone::at` gives the offset of that instant. An email says its moment in the
  person's zone, else the project's, else UTC: `services/src/shared/clock.rs` (`mail_moment`) reads the offset from the database's zone
  rules and `Zone::moment` writes the text (issue #1001). The names of the zones are
  `core/src/time/zones.rs` (from `crates/core/data/time-zones.txt`): an old name of the tz database's `backward` file is kept as
  the zone it links to.
- Database models (`headla-core`), API DTOs (`crates/api/src/<domain>/dto.rs`) and the shapes of `headla-wire` are
  separate. A DTO builds the shape of its answer and `serde_json::to_value`s it; the admin's `features/<domain>/api.rs` returns
  shapes through `admin/src/api/typed.rs` and the pages read their fields. What the project defines itself (the fields of an item,
  a filter or a policy document, the options of a control) stays a `serde_json::Value` held by a typed field. Wiring: `AppState { services }` reaches the controllers through axum `State`.

## Where code goes

### Domains

The layers are crates; the domains are folders with **one set of names on every layer**: `core`, `db`, `services`,
`api`, `wire`, the admin `features/`, `crates/check/src/steps/` and `docs/`. A layer may lack a domain (presentation has
no repository), but may not have a folder outside this list; `crates/arch/tests/domains.rs` fails for one. A new domain
needs an issue that says so.

| Domain | Owns |
|---|---|
| `auth` | sign-in, sessions, tokens, two-factor, recovery, one-time links, devices, API tokens, first-run setup, sign-in providers |
| `users` | users, invites, profile, account (email, password), preferences (language, time zone, theme) |
| `access` | roles, grants, column grants, row policies, system resources |
| `model` | collections, fields, field types, relation kinds, DDL and its preview, renaming |
| `presentation` | controls, formats, layouts |
| `items` | read, write, query, filters, calculated fields, form rules, translations, revisions |
| `search` | terms, term classes, text matchers, indexes, project-wide search |
| `files` | file metadata, upload, download, transforms, media library |
| `i18n` | project languages, language tags and lookup, fallback order |
| `views` | saved views: layout, columns, sort, filter, page size |
| `mail` | settings, templates (built-in and custom, per language), outbox, sending |
| `jobs` | queue page, retry, cancel; each domain registers its own handlers |
| `automations` | webhooks, triggers, steps, run history |
| `settings` | the settings sections (Project, Security, Email, Files) |
| `activity` | activity list, security events, log export and sinks |
| `transfer` | export and import formats, CSV rules, backups, schema snapshot |
| `system` | health, server info, demo seed |

Today `auth`, `users`, `access`, `model`, `presentation`, `items`, `search`, `files`, `i18n` (the server's own words, `core` only),
`mail`, `jobs`, `automations`, `settings`, `activity` and `system` have code; the other two names (`views`, `transfer`) are reserved for
the domains whose issues have not started.

Server code of a domain lives in `core/src/<domain>/` (types and pure rules), `db/src/repositories/<domain>/` (SQL),
`services/src/<domain>/` (rules; each domain has a `build` that wires its services, so `lib.rs` only calls them; a new
service is not a field of `Services`: it implements `Wired` in its domain folder and is reached with
`services.get::<TheService>()`, built once on first use, so it edits nothing in `lib.rs`, #297) and
`api/src/<domain>/` (`mod.rs` routes, `handlers`, `dto`). `core` also has the vocabulary every domain shares (`error`,
`net`, `time`), `services` has `shared/` (the context, the CRUD helpers, the clock, the address check, the room and the slots that callers share, the wiring by type) and `testing/`,
`api` has `http/` (`extract`, `middleware`, `problem`, `reply`, `cookie`, `edge`, `holds`, `state`, `error`, `openapi`, `routes`). A body that is no upload is read by
`extract/whole.rs` alone, which holds it to its size, its time and the room of all bodies (issue #1859).

### Crates

| Crate | Role |
|---|---|
| `core` | pure shared vocabulary, grouped by domain; also compiled into the admin |
| `db` | SQL, grouped by domain; depends on `core` only |
| `services` | business rules, grouped by domain; wiring only in `lib.rs` and `shared/wiring.rs` |
| `api` | HTTP only, grouped by domain |
| `access`, `cache`, `events`, `jobs` | small and focused: permissions, Redis, the event bus, the job queue |
| `mail` | sending and templates (a registry) |
| `secrets` | `Keyring` and `SecretBox` |
| `net` | the one outbound HTTPS client, with its allow-list and HMAC signing |
| `wire` | serde-only request and answer shapes shared by `api` and the admin, one module for each domain (written with `Serialize`, read with `json_read!` so the admin stays small) |
| `server` | thin: CLI, config, wiring, serve, TLS |
| `check`, `testkit` | self-test runner (steps by domain; `bench/` is the benchmark suite) and test support |
| `registry-build` | a build helper (std only) that generates the module list of a registry folder, so a new entry is a new file |
| `testroot` | a test helper (std only): `manifest_dir` reads `CARGO_MANIFEST_DIR` when the test runs. Every test that reads the repository calls it as `headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))`; `crates/arch/tests/manifest_reads.rs` fails for any other read of the variable, a local copy of the lookup included (issues #344, #345 and #440). `recorded` holds a test's output to the copy recorded next to it (`*.golden.txt`, issue #533). `cluster` starts a PostgreSQL server of a test's own, for roles and settings that belong to the whole server (issue #1537) |
| `arch` | tests only: the architecture rules |
| `admin` | the Dioxus web admin |

Allowed edges (checked by `crates/arch/tests/crates.rs`; a crate that is not in the table is an offender): `server →
api, services, access, db, cache, events, jobs, mail, secrets, net, wire, core`; `api → services, wire, core`;
`services → access, db, cache, events, jobs, mail, secrets, net, core`; `mail → jobs, secrets, core`; `jobs → events,
core`; every other library crate `→ core` only; `admin → core, wire`; `check → server, testkit, testroot` (the self-test runs the fake provider of `testkit`); `arch` may read anything and
nothing depends on it. Any crate may use `registry-build` in its build script, and any test or build section may use `testkit` and `testroot` (issue #440: never a normal dependency, except in `check`);
the standalone crates below may use none of them.
A new crate is a new row of the table and a new row here.

### Standalone crates

A part of Headla that is useful on its own is written as its own crate with **no dependency on any other Headla crate**,
in any section: not even `testkit`, `testroot` or `registry-build` in its test or build sections (issue #285). It has a
small public API, its own docs, examples and tests, and Headla uses it only through that API. `STANDALONE` in
`crates/arch/src/crates.rs` lists these crates, and `crates/arch/tests/crates.rs` fails for any edge from one of them
to a Headla crate (a `headla-*` key, a dotted `[dependencies.headla-*]` section, a renamed `package`, a `path`, or a
`key.workspace = true` whose key the root `[workspace.dependencies]` points at a Headla crate; comments are not read).
The same test fails for a standalone crate without a `README.md`, a program in `examples/` or a test of its own, and
`crates/arch/tests/docs_agree.rs` holds this table to that list.

| Crate | Stands alone because |
|---|---|
| `registry-build` | a std-only build helper: scans a folder of entry modules and writes their list |
| `testroot` | a std-only test helper: the crate folder read when the test runs, recorded test output, a watchdog for endless loops, a throw-away PostgreSQL server |

Planned standalone parts, each a new crate and a new row here when its issue builds it: the editor (code, Markdown, rich
text, issue #279), and possibly the data table, the filter builder, the date, time and number parsing, slug conversion,
the colour and icon pickers, and the self-test browser driver.

Publishing is decided per crate after v0.1, and only once its API is stable: semantic versioning, published under the
Headla organisation by the Headla Team, under `MIT OR Apache-2.0` (free for everyone, businesses
included). Until then every crate keeps `publish = false` and the workspace licence.

### Admin layers

Each layer depends only on those before it: `platform` ← `theme`, `i18n` ← `components` ← `presentation` ← `features`
← `app`.

- `platform/`: where the browser is called (`web_sys`, `js_sys`, `wasm_bindgen`): DOM, measuring, focus, storage,
  clipboard, download, history, location, locale, time, media queries, URLs, key presses (`keys.rs`), the focus of a
  dialog (`focus.rs`) and the HTML of an editable area (`editing.rs`). No other file names the browser
  (`crates/arch/tests/layers.rs`, with no baseline). `util/` holds
  what needs neither the browser nor UI (ids, timestamps as text, the late write of a signal), `theme/` the contrast check of the themes, and
  `app/title.rs` the page titles.
- `theme/` and `i18n/`: design tokens and `data-theme`; the message catalogue (`t!`), direction and locale formatters.
- `components/`: only group folders (`inputs`, `overlays`, `navigation`, `data`, `feedback`, `icons`). Components take
  props and emit events; they never call the API and never read feature or app state (`crates/arch/tests/layers.rs`, with no
  baseline). What the app lends them is a small context type of the component group, provided in `AppState::provide`: `Shell` (go
  to a page, open or close the right panel), `Announcer`, `LoadedIcons` and `TableHost`; without one (a unit test) a component does
  nothing. The label of a status badge is not in `components/data/status.rs`: each feature registers its own table in
  `features/<domain>/labels.rs`, and `app/labels.rs` lists them. `data/data_table` is the one list component. It is one grid (issue #1212): the
  column template is written once, in `grid.rs`, and the header and every row take it (`crates/arch/tests/table_grid.rs`).
- `presentation/`: `controls/<id>/`, `formats/<id>/`, mirroring the server ids, and the generic options editor.
- `features/<domain>/` (`auth`, `users`, `access`, `model`, `items`, `search`, `settings`, `activity`, `jobs`, `automations`, `files`, `not_found` and `gallery`): a
  page, its API calls and its state together (`mod.rs`, `routes.rs`, `api.rs`, `state.rs`, `pages/`, `components/`). A
  feature names another only through the names its `mod.rs` exports or through the alias of its `api` module.
- **Tasks that outlive their component** (issue #1234): code inside `spawn_forever` writes a signal only with `set_if_alive`
  (`admin/src/util/late.rs`), which does nothing when the page that owned the signal was left, and copies what it reads of a signal before
  it sends a request (`crates/arch/tests/late_writes.rs`; the signals of the state of the app are listed in `crates/arch/src/late_writes.rs`).
- **Page kinds** (issue #495): a page is a list page (the whole width) or a form page (a readable column, and for the item page a rail of
  details beside it from 1200 px). Each route says which in `Screen::kind`, the page frame (`components/navigation/page_frame.rs`) writes it as
  `data-kind`, and `styles/layout/form-page.css` sets the widths; a page of `features/` never sets a width (`crates/arch/tests/page_kinds.rs`).
  Which area of the item form a field stands in is `meta.place` (`core/src/presentation/place.rs`; a control gives the default).
- `app/`: the shell (header, sidebar, right panel: its views are the registry `shell/aside/panels`), the state (session, schema, shell layout, saved preferences) and the
  route-to-page table. Each feature has a `routes.rs` with its own `Route` type that implements `Screen` (`parse`,
  `path`, `title`, `panel`, `section`, `needs`, `render`; `needs` is the privilege a person needs to use the page, issue #544: the
  shell draws the no-access screen for one who lacks it and the navigation leaves its link out, as `GET /users/me/abilities` says); `router::Route` has one variant for each feature (one line in its
  `routes!` list), and the management pages are one module each in `app/shell/nav/` (a `NavEntry` in `ENTRY`, generated into a list by
  `build.rs`): Users and Activity are entries of the sidebar (group `main`), the pages that set the project up are listed by the Settings hub
  (`app/shell/hub.rs`; each names its group: data, developer, project or system; `app/shell/groups.rs` holds the groups, the folders
  of the collections and the closed headings as pure code). A new page edits one feature and adds one file to `nav/`; a new feature adds one
  variant and, if it has a link, one file to `nav/` (`crates/arch/tests/routes.rs`, `crates/arch/tests/nav_pages.rs`).

Phones and tablets: the shell is a menu button up to 900 px (`layout::PHONE`; the sidebar and the right panel slide in over
the page, close with a tap outside, a followed link or Escape, and the panel starts closed after a reload), and on windows up to
600 px every button, link and field is at least 44 px (`admin/styles/layout/phone.css`). The self-test step `phone`
(`crates/check/src/steps/ui/phone/`) opens every screen at 390 px and 768 px and fails for a sideways scroll outside a table's own
area, anything drawn outside the window, text that is cut off, a target under 44 px or an axe-core finding at 390 px;
`phone-setup` does the same for the first-run setup page. `headla-check --phone` prints the same findings by screen, and
`--screenshots` takes its pictures at 1440, 768 and 390 px.

Styles are in `admin/styles/` (`tokens/light.css` and `tokens/dark.css`, then `base`, `layout`, `components` and
`features` files); `order.txt` lists them in the order of the cascade and the build script joins them into the one
`/admin/headla.css`. Its lines `components/*` and `features/*` stand for every file of that folder that no other line
names, in name order, so a new stylesheet there needs no line (#297); name a file only when it must come earlier. The dark tokens are written once and the build selects them with `[data-theme="dark"]` and, for
"system" (the default), with the media query `prefers-color-scheme: dark` unless the theme is `light`.
`crates/arch/tests/styles.rs` fails for a colour outside the token files (a colour in a CSS comment does not count, so an issue number such as `#250` in a comment passes), for a style file that `order.txt` does not
list (by name or by its folder line), and for a colour written in Rust, except in the files of the colours people choose (the picker, the icon palette,
the colour control and the gallery sample: `COLOUR_CHOICES` in `crates/arch/src/styles.rs`).

Messages: the text of the admin is in `admin/locales/en.ftl` (Fluent, English is the source; one `key = text` per line,
keys `<domain>-<page>-<what>`, `{ $name }` placeholders) and is written in code as `t!("key")` or
`t!("key", name = value)` (`admin/src/i18n/`). A text a table of labels needs before it is drawn is `key!("key")` and is
looked up with `text(key, &[])` when it is drawn; a plural is two messages, `-one` and `-other`; the words of a stored code
(`select`, `suspended`) are `code-<code>` messages read by `i18n::codes::label`. A text that several pages share is
`common-<what>`. The admin has no text of its own in components: `crates/arch/tests/hardcoded_text.rs` fails for a text node
of `rsx!`, an attribute that holds words or a sentence written as a literal; `baselines/hardcoded-text.txt` lists what is not
words for a reader (key names, CSS classes, example values, proper nouns, the component gallery's sample data) and can only
shrink. `crates/arch/tests/messages.rs` fails for a key used that `en.ftl` lacks, a key of the file that no `t!` uses, a key in
another language's file that English lacks, and a language that lacks a key of English: a missing translation fails the build.

Languages: each person picks the language of the admin in the header menu or on the account page; it is saved with the account
(`PATCH /users/me/preferences`, `language`, an RFC 5646 tag) and, until there is a choice, follows the browser
(`i18n::languages::negotiate`). A language is one file, `admin/locales/<tag>.ftl`, that names itself (`language-name`) and its
direction (`language-direction`, `ltr` or `rtl`) and its plural rule (`language-plural`, a rule shape named in `i18n/plural.rs`:
`one-other`, `zero-one-other`, `arabic`); `headla-registry-build` finds the files at build time, so a new language is
that one file. English and Arabic are there. The whole screen is drawn again when the language changes. Dates,
times and numbers use the locale of the language (`i18n::dates`, `i18n::numbers`). For a language written from right to left
`lang` and `dir` are set on `<html>` (`platform/language.rs`, and `theme-init.js` before the first paint), the style files use
logical properties (`margin-inline-start`, never `left`/`right`), `styles/layout/rtl.css` turns the few things that are not
symmetric (icons that point, code, inputs of numbers) and the arrow keys of radio groups and calendars go the other way. Every
request of the admin carries its language as `Accept-Language` (`api/client.rs`), and the server writes its own words in it
(issue #239): `core/src/i18n/` reads one catalogue for each language, `crates/core/locales/<tag>.ftl` (English is the source, the
same tags as the admin), picks the language of a header (`negotiate`), and writes the title and fixed message of a problem
(`problems`, called once in the `add_instance` middleware), the names of the built-in roles, the help of the fields Headla makes and
the names of the filter operators (`builtin`, used by the role and field answers and by the admin's filter chips). A message the server
builds from names stays English, and so does a name a person changed. A new language of the admin is also a file in
`crates/core/locales/`; `crates/core/src/i18n/i18n_tests.rs` fails for a language that lacks a message or the title of a problem code.

Text size and font (issue #269): each person chooses a text size (small, default, large, larger) and the high-legibility font Atkinson Hyperlegible on the
account page; both are saved with the account (`PATCH /users/me/preferences`) and set as `data-text-size` and `data-font` on `<html>` before the
first paint (`theme-init.js`). The root size is the browser's size times the chosen scale (`styles/base/reading.css`), so every length of
the stylesheet is in rem (N px is N/16 rem; only hairlines up to 2 px, the 44 px touch target with what completes or centres it, the units of a drawing and the 16 px under which
iOS zooms to a field stay in px, `crates/arch/tests/reading_styles.rs`). The columns of a list are written in px for the default size
and scaled in one place (`use_columns` in `admin/src/components/data/data_table/host.rs`).
A page of `features/` that sets an inline length writes rem too.

Fonts: the text is the person's system font (`-apple-system`, `BlinkMacSystemFont`, `Segoe UI`, `Roboto`), then the bundled Inter,
then Inter Fallback, at 15 px (`admin/styles/base/base.css`, one stack, no stylistic sets). Arabic adds the bundled Noto
subset (`body:lang(ar)`); its face loads only when a letter of its script is drawn (`unicode-range`, `fonts.css`).
Tables and data lists use tabular figures. The self-test step `typography` (`crates/check/src/steps/ui/typography.rs`) checks the stack,
the sizes and that no face failed; `crates/arch/tests/styles.rs` checks the files and the licence.

Icons are Lucide only (pinned by version and checksum, [docs/lucide.md](docs/lucide.md)), colours are tokens, and
visible text goes through `t!`. The logo is four SVG files in `admin/assets/brand/`; the header and the sign-in, setup and recovery
pages draw it once (none of them names the version, issue #1374) from the `--logo` token (the colour-on-light mark in the light theme, the colour-on-dark one in
the dark theme), the favicon follows the browser's light or dark tabs, and the loading indicator
(`components/feedback/loader.rs`) draws the same mark with its beams pulsing and its ring turning, off under
`prefers-reduced-motion`. The sign-in panel is drawn by `styles/features/auth.css`.

## Registries

Anything that comes in **kinds** is a registry entry, never an enum that other files match. A registry is a trait with
one module per entry, and one list that is **generated** from the folder at build time (`crates/registry-build`: every
`<id>.rs` and `<id>/mod.rs` in the folder is an entry, the file name with `_` for `-` is the id). A new kind adds files
and edits none of the existing ones. Ids are the strings that are stored, so no data changes. A registry is a value (kept
in `Context` on the server and in a context in the admin), so extensions can add entries later. If adding a kind seems to
need an edit to existing code, the trait is missing something: stop and write that gap as an issue.

| Registry | Server module (and trait) | Admin | Recorded copy |
|---|---|---|---|
| controls | `core/src/presentation/controls/<id>.rs` (`ControlSpec`, `ControlRules`) | `presentation/controls/<id>` | `docs/reference/controls.md` |
| formats | `core/src/presentation/formats/<id>.rs` (`FormatSpec`, `FormatRules`) | `presentation/formats/<id>` | `docs/reference/formats.md` |
| filter operators | `core/src/items/filter/operators/<op>.rs` (`OperatorSpec`: its label, the shape of the value it takes, an example) and `db/src/query/operators/<op>.rs` (`OperatorSql`) | the filter row reads core's list | `docs/reference/access-rules.md`, `crates/db/tests/operator_sql.golden.txt` |
| rule variables | `core/src/items/filter/variables/<id>.rs` (`VariableSpec`: its label, an example (required: a whole filter that names it), one value or a list, whether it is about the signed-in person, whether it matches nothing while it is empty, whether its value changes with the time, the keys it takes) and `db/src/query/variables/<id>.rs` (`VariableSql`: its SQL) | | `docs/reference/access-rules.md` |
| counts of a list | `core/src/items/counts/<id>.rs` (`CountSpec`: what it counts, whether `count=*` asks for it) and `db/src/repositories/items/counts/<id>.rs` (`CountSql`: its SQL) | | |
| field types | `core/src/model/types/<id>.rs` (`TypeSpec`) and `db/src/query/types/<id>.rs` (`TypeSql`) | | |
| relation kinds | `core/src/model/relations/<kind>.rs` (`RelationKind`) and `db/src/repositories/model/relations/<kind>.rs` (`RelationSql`) | | `docs/reference/relations.md` |
| relation recipes | `core/src/model/recipes/<id>.rs` (`Recipe`: plans the schema steps of a relation) | `presentation/relations/<id>` (`RelationView`: define form, diagram) | `docs/reference/relations.md` |
| ID types | `core/src/model/id_types/<id>.rs` (`IdTypeSpec`: the kind of key, whether it keeps the order of making, how a new key is made) | `features/model/id_types/<id>` (`IdTypeView`: its name and line of help in the New collection form) | |
| kinds of key | `core/src/model/key_kinds/<id>.rs` (`KeyKindSpec`: how a key is read and described, the `id` field type, the stand-in) and `db/src/query/key_kinds/<id>.rs` (`KeyKindSql`: the key and link column types, how a key is bound) | | |
| settings sections | `core/src/settings/sections/<id>.rs` (`SettingsSection`) | | |
| mail templates | `mail/src/templates/builtin/<id>/` (`mod.rs`, `en.txt`, `en.html`) | | `crates/mail/tests/template_render.golden.txt` |
| sign-in methods | `services/src/auth/methods/<id>.rs` (`AuthMethod`) | `features/auth/methods/<id>` (`SignInView`: the form or button of the sign-in page, the row of the account page) | |
| second factors | `services/src/auth/factors/<id>.rs` (`SecondFactor`) | | |
| storage drivers | `services/src/files/drivers/<id>.rs` (`DriverKind`: what it is, the variables it reads, its `Storage` built from them; `HEADLA_FILES_DRIVER` picks one) | | |
| export formats | `services/src/items/export/formats/<id>.rs` (`ExportFormat`: its media type, its extension, how it writes a head, a batch of rows and a foot) | | |
| picture formats | `services/src/files/codecs/<id>.rs` (`PictureCodec`: its media type, whether `format=auto` answers it, how it reads and writes a picture) | | `docs/files.md` |
| log sinks | `services/src/activity/export/sinks/<id>.rs` (`SinkKind`: what it is, the variables it reads, its check, its sink) | | `docs/reference/log-export.md` |
| events | `core/src/<domain>/events.rs` (`EVENTS` of `EventSpec`) | | `docs/reference/events.md` |
| system resources | `core/src/<domain>/resources.rs` (`Resource`, with the `group` its privileges row sits under) | the privileges page reads the list | |
| expression functions | `core/src/items/expr/functions/<id>.rs` (`ExprFunction`: signature, about and `call` on plain JSON values; the engine is `items/expr`, the `cel` crate) | | |
| rule actions | `core/src/items/rules/actions/<id>.rs` (`RuleAction`: label, about, phase and `apply` on the `Form` that `evaluate` builds; the same code previews in the admin and enforces on the server) | the rules tab lists the registry | |
| self-test steps | `crates/check/src/steps/<domain>/<file>.rs` (`STEPS` of `StepInfo`) | | |
| management pages | | `admin/src/app/shell/nav/<id>.rs` (`NavEntry`: test id, label, icon, route (what its page needs is what the entry needs), group, order; the groups are in `admin/src/components/navigation/groups.rs`) | |
| panel views | | `admin/src/app/shell/aside/panels/<id>` (`PanelView`: what the right panel draws for a page; a page names its view by id in `Screen::panel`) | |

The completeness of controls and formats (a server module, an admin module, a gallery entry and a heading in the
reference page) is checked by `crates/arch/tests/registries.rs`; each other registry has a test that fails when the two
halves of an entry disagree (`crates/core/src/registry_tests.rs`, `crates/db/src/query/query_tests.rs`, `admin/src/features/model/id_types`, and the
scenario tests `crates/services/tests/{relation_kinds,auth_methods}.rs`, which run one scenario for every registered
entry).

### How to add a …

Each recipe lists the files to **create**. No list, enum, match, route or docs page is edited, except where the recipe
says so.

- **Control or format.** (1) Server: `crates/core/src/presentation/controls/<id>.rs` (or `formats/<id>.rs`). It has
  `pub static ENTRY` of a type that implements `Entry`, `ControlSpec` and `ControlRules` (or `FormatSpec` and
  `FormatRules`): label, description and icon, the data types it fits, where it is the default, its options described
  once (`OptionSpec`), the checks of those options and of a written value, and its tests; one `control_entry!` (or
  `format_entry!`) call writes the entry, and `presentation/blocks.rs` holds the options and checks controls share. (2) Admin:
  `admin/src/presentation/controls/<id>.rs` (a folder `<id>/mod.rs` when it has parts of its own) or `formats/<id>.rs`,
  with `pub static ENTRY` that implements `ControlView` (the editor) or `FormatView` (the cell) and its `gallery()`
  entry. The options editor of the data model page is built from the `OptionSpec`s. (3) Run
  `cargo test -p headla-arch --test registries -- --ignored bless`; it writes `docs/reference/controls.md` and
  `formats.md`.
- **Filter operator.** A module in `core/src/items/filter/operators/` (label, whether it takes a value, whether the
  admin offers it) and one in `db/src/query/operators/` (its SQL), and its name in each file of `crates/core/locales/` (`operator-<id>`). Record the SQL with
  `cargo test -p headla-db --test operator_sql -- --ignored bless`.
- **Rule variable** (`{"_fn": "<id>"}` in a rule or filter). A module in `core/src/items/filter/variables/` (label, one value or a list,
  whether it is about the signed-in person, whether its value changes with the time (a read that depends on it is not cached), the
  other keys it takes) and one in `db/src/query/variables/` (its SQL and the type of it, which decides the columns it can be
  compared with). Add its exact SQL to `crates/db/tests/rule_variables.rs`.
  A variable about a moment reads its `offset` (`"-7d"`) with `core/src/items/filter/offset.rs`.
- **Field type.** A module in `core/src/model/types/` (API name and aliases, how a written value is read and checked,
  whether it is a relation, whether it has a column) and one in `db/src/query/types/` (the PostgreSQL type, the column,
  binding, search and sort, the `_contains` template). A type with no column (`has_column` false: one-to-many,
  many-to-many and the side of a one-to-one without the key) is left out of `CREATE TABLE`, `ADD COLUMN`, the row builders of an item write, filters, sorts, searches and
  aggregates (a filter or sort on it is refused), and is read and written through its relation kind. One edit is needed: the variant of the closed `FieldType` enum, whose exhaustive
  match is the safety net. `crates/arch/tests/enums.rs` fails for a `FieldType::Variant` written outside those two
  folders and outside tests.
- **Relation kind** (how a field is stored). A module in `core/src/model/relations/` (label, one or many, the field it defines,
  the rule for a removed target, default control and format, the phase of a nested write, `parse_nested`, the keys of a batch
  of rows and how a found target is attached) and one in `db/src/repositories/model/relations/` (the foreign key, the row in
  `headla_relations`). The deep read (`author.name`, `*,author.*`) is `services/src/items/read/expand.rs`: it asks the kind
  for the keys, reads the targets through the item repository's ordinary `by_ids` read with the caller's grants, column
  grants and row-level security, and asks the kind to attach them, so a kind never reads rows and needs no other edit. A kind
  whose field has no column (one-to-many, many-to-many) says where the rows that link back are (`link`: the collection and the
  columns that hold the key of the item and of the target); the same read finds them (`ItemRepository::linked`, the caller
  needs the grant on that collection too) and the keys found are what the targets are read for. A nested write
  (`services/src/items/write/graph.rs`, `links.rs`) turns the item and what its fields create, update, link and unlink into one
  batch (`ItemRepository::apply`: one transaction, one activity entry for each write); every write is checked like a write of
  its own, and a refusal anywhere changes nothing. The shared suite `crates/services/tests/relation_kinds.rs` makes each kind
  with the recipe of the kind (`RelationKind::made_by`) and needs no line for a new kind. A kind may let a field choose its
  `ON DELETE` rule (`delete_rules`, `Field::on_delete`) and may be `exclusive` (a one-to-one: a target belongs to one item at
  most, enforced by a `UNIQUE` constraint, and linking one that another item holds is a 409 that names the field). A nested
  value that holds one target (`parse_one`) may make or change it before the item (the side with the key) or after it. See
  `docs/data-model.md`.
- **Relation recipe** (a way to relate two collections in the data model editor: many-to-one, one-to-many, many-to-many). A
  module in `core/src/model/recipes/` (`Recipe`: its label, and `plan`, which checks the names against the data model and
  returns the steps, a new collection or a new field) and one entry in `admin/src/presentation/relations/<id>.rs`
  (`RelationView`: the form that defines a relation, its diagram and sentence, and a `gallery()` entry). The schema service
  runs a plan in one transaction and records it in the activity log (`POST /relations`), and prints the same plan as SQL
  for the preview (`?preview=true`); the field editor draws the form of the recipe it is given. Run the `bless` test for
  `docs/reference/relations.md`.
- **ID type** (how the key of a collection's items is made). A module in `core/src/model/id_types/` (`IdTypeSpec`: the kind of key, a
  number or a UUID, whether keys sort in the order of making, and `new_key`, which calls the one key generator `Key::random` or
  `Key::time_ordered`) and one in `admin/src/features/model/id_types/` (`IdTypeView`: its name and its line of help). The New collection form,
  the `id` field of the data model page and the right panel read the registry; `every_id_type_has_an_admin_view` in
  `crates/arch/tests/registries.rs` fails for an ID type with no admin file. See `docs/data-model.md`, "ID types".
- **Kind of key** (what the key column of a collection holds: a number, a UUID, a text key). A module in `core/src/model/key_kinds/`
  (`KeyKindSpec`: how a key of the kind is read and described, the field type of the `id` field, the value that stands in for a
  key not yet known, whether the database counts the keys up) and one in `db/src/query/key_kinds/` (`KeyKindSql`: the type of the
  key column and of a link column, how a key is bound). A `KeyKind` is a handle to an entry, stored as its id; an ID type names
  its kind. `Key` keeps one value type per kind (`items/key.rs`). `a_key_kind_is_named_only_in_its_modules_and_in_tests` in
  `crates/arch/tests/enums.rs` fails on code that picks out one kind elsewhere; `every_kind_has_its_sql_and_its_description`
  holds the two halves together.
- **Settings section.** A module in `core/src/settings/sections/` (label and icon, the request keys, the names it shows
  and grants, which are public, reading a key into a patch, applying and checking its part). Its values are two edits:
  `Settings` and `SettingsPatch`; storage stays one row with a column per setting, so a migration column is also
  needed. A test checks that the section names are `FIELDS`, `PUBLIC_FIELDS` and `PRIVATE_FIELDS`.
- **Mail template.** A folder `mail/src/templates/builtin/<id>/` with `mod.rs` (the id and the variables), `en.txt`
  and `en.html`. Record how it renders with `cargo test -p headla-mail --test template_render -- --ignored bless`.
  A store that reads somewhere else implements `TemplateStore` and goes in front of `BuiltinStore`.
- **Sign-in method or second factor.** A module in `services/src/auth/methods/` (`AuthMethod`: label, flow, settings,
  `who`, `start`, `complete`, `enrol`, `covers_second_factor`; it gives a `Proof`) or in `services/src/auth/factors/`
  (`SecondFactor`: `meta`, `recognises`, `find`, `use_up`). The engine, the routes (`GET /auth/methods`,
  `POST /auth/{method}/start`, `GET|POST /auth/{method}/callback`, `POST /auth/{method}/enrol`) and the OpenAPI
  document need nothing. `crates/services/tests/auth_methods.rs` runs a credentials method through the scenario. The admin
  half is a folder `admin/src/features/auth/methods/<id>/` whose `mod.rs` has `pub static ENTRY` of a `SignInView` (`sign_in`: what
  the sign-in page draws for the method, given the flow the server names; `account`: its row in the account page; `gallery`);
  the sign-in page reads `GET /auth/methods` and draws the view of each method by its id, so a method is no edit to
  `features/auth/pages/login`. `every_sign_in_method_is_complete` in `crates/arch/tests/registries.rs` fails for a method
  of the server with no admin folder or no gallery entry. Shared parts of the views live outside the folder
  (`features/auth/components`), because every other file in it is an entry.
- **Storage driver.** A module in `services/src/files/drivers/` (`local`, `s3` are the examples) with `pub static ENTRY` of a
  `DriverKind`: `about` (one sentence), `variables` (each variable it reads and what it is, made with `variable` or, when it holds a secret, `secret`) and `build` (its `Storage`
  from the values, with a warning, or why it cannot be built). `StorageChoice::collect` reads `HEADLA_FILES_DRIVER` and the variables
  of every driver, so the server's configuration names none of them. A variable that holds no secret gets its line in `NO_SECRET` (`crates/server/src/config/secret_tests.rs`).
- **Log sink.** A module in `services/src/activity/export/sinks/` (`file`, `webhook` are the examples) with `pub static ENTRY` of a
  `SinkKind`: `about` (one sentence), `options` (the variables it reads: the key of each `OptionSpec` is the name of the variable, and `secret` declares one that holds a secret),
  `build` (its `Sink` from the `Values` of its variables, or None when it is not asked for) and `check` (what is wrong with them, or a
  warning). `Settings::collect` reads the variables of every sink and keeps them by sink id, so no other file names a sink or a
  variable (`crates/arch/tests/log_export_sinks.rs`), but for the `NO_SECRET` line of one that holds no secret, as for a storage driver. Write `docs/reference/log-export.md` with
  `cargo test -p headla-services --test log_export_reference -- --ignored bless`.
- **Event.** An `EventSpec` in the `EVENTS` list of `core/src/<domain>/events.rs` (the name as a constant, its data,
  its publisher and one sentence); a domain that has no such file yet adds it and one line in
  `core/src/jobs/events.rs`. Write `docs/reference/events.md` with
  `cargo test -p headla-arch --test registries -- --ignored bless`.
- **System resource.** A `Resource` in `core/src/<domain>/resources.rs`; a domain that has no such file yet adds it and
  one line in `core/src/access/resources.rs`. Its `columns` are `FieldRules`: the
  fields a grant can be limited to and the privileges the service of the domain applies such a list to. For any other privilege, or with
  no rules, a column list is refused (issues #1095 and #1140). Reading and writing can have different fields, as for people (issue #1142).
  The words of each field in the Access table are the message `access-field-<area>-<field>` of the admin. What the area guards beside those fields asks for the whole grant (`require_whole`, issue #1140). The grant check and the privileges page read the list.
- **Expression function** (calculated fields and form rules, [docs/formulas-and-rules.md](docs/formulas-and-rules.md)). A module in
  `core/src/items/expr/functions/` with `pub static ENTRY` of an `ExprFunction`; it reads and writes plain JSON values and its name is called
  in a formula. Nothing else is edited. A name the engine already has (`size`, `string`) cannot be used.
- **Rule action.** A module in `core/src/items/rules/actions/` with `pub static ENTRY` of a `RuleAction` (`apply` changes the `Form`: hide,
  require, lock, give a value or refuse). `evaluate` and the server's `on_write` read the registry; the rules tab lists its labels.
  An action that gives a value has the phase `Before`: `rules/order.rs` puts it among the formulas, each after the fields it reads.
- **Self-test step.** The step in `crates/check/src/steps/<domain>/<file>.rs` with its `StepInfo` in that file's
  `STEPS`; a new file is one `mod` and one entry in the `steps()` list of its domain. `plan.rs` says which share the
  main browser and which run beside it; `steps/steps_tests.rs` holds the names of the report.
- **Panel view.** One module in `admin/src/app/shell/aside/panels/` (a file, or a folder with `mod.rs`) with `pub static ENTRY` of a type that
  implements `PanelView` (`id` is the name the page gives in `Screen::panel`, `render` draws the panel for the route). A page whose facts
  need its own calls puts the panel component in its feature (`features/<domain>/panel.rs`) and exports it from the feature's `mod.rs`.
  The shell draws nothing for an id it does not know, and the test `panels_tests.rs` checks the ids.
- **Admin page.** In `admin/src/features/<domain>/`: `pages/<page>.rs`, its API calls in `api.rs`, its state in
  `state.rs`, and one arm in that feature's `routes.rs`. A page of a new feature adds a feature folder with a `Route`
  that implements `Screen`, one variant in `router::Route` and, if it has a link, one file in `admin/src/app/shell/nav/`. Text goes through
  `t!` with a key in `admin/locales/en.ftl`.
- **Language of the admin.** One file, `admin/locales/<tag>.ftl`: it has `language-name`, `language-direction`, `language-plural` and every key of `en.ftl`
  (`crates/arch/tests/messages.rs` fails for a key it lacks), and one file of the server's own words, `crates/core/locales/<tag>.ftl`, with every
  key of its `en.ftl` (`crates/core/src/i18n/i18n_tests.rs` fails for a key or a problem code it lacks). Nothing else is edited.
- **API endpoint.** In `api/src/<domain>/`: a route in `mod.rs`, a handler in `handlers`, its bodies in `dto`; the rule
  in `services/src/<domain>`; SQL in `db/src/repositories/<domain>`. Update the OpenAPI golden file with
  `cargo test -p headla-api --test openapi_golden -- --ignored bless`, add an example of its body to `crates/arch/api-examples/<part>.json`, write the
  API reference with `cargo test -p headla-arch --test api_reference -- --ignored bless` and describe the change in the CHANGELOG.
  Say in `server/tests/access_matrix.table` who may call it (one line, with a good body; issue #1375): a route without a line is refused
  by `crates/arch/tests/access_matrix.rs`, and `server/tests/access_matrix.rs` asks it as every kind of caller.
  A route that takes an ID also gets a line in `server/tests/object_ids.table` (issue #1376), which `object_ids.rs` asks for another person's object.
- **Domain.** An issue that says so; then the folder with the same name on every layer that has code for it, and a row
  in the "Domains" table above and in the prompt (`docs_agree.rs` holds the two lists together).
- **Crate.** An issue that says so; then a row in `ALLOWED` of `crates/arch/src/crates.rs` and a row of the "Crates"
  table above.

## Size rules

- Files stay at 300 lines or fewer, tests included, and functions under 50 (`crates/arch/tests/sizes.rs` checks the
  files).
- `clippy.toml` sets `too-many-lines-threshold = 60` and the workspace denies `clippy::too_many_lines` in every crate.
- Every module starts with a `//!` line that says what it owns (checked by `crates/arch`).
- Test files in `src/` are named `*_tests.rs` (or `support.rs` for a helper of tests).
- No file is an exception. Long data tables are constants, not functions (`services/src/system/seed/content.rs`).

## Baselines

A baseline is the list of offenders of a rule the code does not meet yet (`crates/arch/baselines/<rule>.txt`, read by
`crates/arch/src/baseline.rs`). A rule that is met has no file. A new offender fails, and so does a listed entry that no
longer offends, so a list can only shrink; never add a line to make a test pass. The layer rules have none left
(the last, `layer_components_up.txt`, went with issue #182); the rest are `hardcoded-text.txt`, `step_calls.txt` and the duplication list below.

The duplication rule (`crates/arch/src/duplication`, issue #503) has a baseline of its own kind: `duplication.txt` holds one line per
file that holds a copied block (the file and a fingerprint of the block's tokens) and, last, the total of duplicated lines,
which must match the lines found (a copy is a block of at least 50 tokens on at least 6 lines that hold its tokens, comments and white space left out:
a comment or blank line inside a copy never counts, for the total or for the 6 lines; in
the crates, the admin, its styles and the `.js` and `.mjs` scripts of both). A new copy fails, and so does a copy that grows or a block swapped in for
another of the same size; a removed one must have the line of its file deleted and the total lowered, so the total only goes down (the key is
the block and its file, never the pair of files the finder matched, so taking one copy of a block found in three files away
asks only for that one line to go). A failing run names
where each new or changed copy is. Test fixtures and vendored files (the minified accessibility checker) are left out only through `crates/arch/duplication-excluded.txt`, one path (a
file, or a folder ending in `/`) and one reason per line.

## Tests

The test rules are in [CONTRIBUTING.md](CONTRIBUTING.md#tests). Where the tests live:

- Unit tests sit next to the logic in `<topic>_tests.rs` files: filter JSON to SQL (`db/src/query/query_tests.rs`), deny
  beats allow (`access/src/decide.rs`), column grants (`access/src/columns.rs`), presets that fill a write in
  (`access/src/presets.rs`, the one entry point of every item write), row-policy compilation (`db/src/rls/compile/compile_tests.rs`), field validation (`core/src/items/value_tests.rs`), query parsing
  (`core/src/items/query.rs`), password policy (`core/src/auth/password_policy.rs`, `services/src/auth/passwords.rs`), token
  handling (`services/src/auth/tokens.rs`), and every service with fake repositories (`services/src/testing`).
- Property tests (`proptest`): `core/tests/query_props.rs`, `db/tests/filter_props.rs`.
- Integration tests against real PostgreSQL and Redis, each in its own schema (`headla-testkit`): `db/tests`
  (migrations on an empty schema, `db reset`, TLS against a throw-away PostgreSQL), `services/tests` (items CRUD with
  permissions, RLS on direct SQL, cache, auth flows, queries, schema changes, settings, one scenario for every relation
  kind and sign-in method), `jobs/tests`, and `server/tests` (the HTTP routes, the Jobs API, sign-in security, API
  tokens, setup, mail, the log export).
- Tests that come from standards sit next to the code: RFC 9457 (`api/src/http/problem`), RFC 6238 and RFC 4226
  vectors (`services/src/auth/twofactor`), Argon2id cost (`services/src/auth/passwords.rs`), JWT algorithm pinning
  (`services/src/auth/tokens.rs`), retry jitter (`jobs/src/retry.rs`). `core/tests/standards_docs.rs` checks that
  `docs/standards.md` and `docs/asvs.md` point at things that exist.
- Upgrade safety (issue #241, [docs/upgrades.md](docs/upgrades.md)): `arch/src/compat` holds the pure rules (the OpenAPI
  document of the branch against `release/openapi.json`, the shape of the answers against `release/answers.json`, the migrations
  that only add, how a breaking change is let through); `arch/tests/compat_*.rs` run them over the real tree and on planted
  changes; `server/tests/upgrade.rs` loads the project of the last release (`release/fixture.sql`), runs the migrations on it
  and compares; `check` runs the self-test on it with `HEADLA_CHECK_RESTORE`.
- Recorded copies: `crates/api/tests/openapi.golden.json`, `crates/db/tests/operator_sql.golden.txt`,
  `crates/mail/tests/template_render.golden.txt`, `crates/services/tests/demo_permissions.golden.txt` and
  `demo_policies.golden.txt` (what every kind of caller may do in the demo project, and its database policies; issue #1091: a
  change to a permission shows there) and `docs/reference/`; each has an ignored `bless` test.
- The API reference (issue #1383): `arch/src/api_reference` writes `docs/reference/api.md` and a page for each part from the golden OpenAPI
  document and `crates/arch/api-examples/`; `arch/tests/api_reference.rs` holds the pages, their examples and their links to it, and
  `api/tests/reference_examples.rs` sends every example, and every request of `docs/queries.md`, to a server.
- Benchmarks (`criterion`): `db/benches/filter_to_sql.rs`, `access/benches/decide.rs`.
- The end-to-end browser self-test: `cargo run -p headla-check -- self-test.json`. It runs its steps in up to four processes side by
  side, each with a server and databases of its own (`crates/check/src/shards/`: `split` gives out the steps, `place` the databases,
  `join` makes one report; issue #1062).
- The benchmark suite: `bench/run.sh` (`headla-check --bench`, code in `crates/check/src/bench/`): latency percentiles, throughput, memory,
  start-up, binary and admin size against `bench/budgets.json`; a run more than 10 % over a budget fails. `bench/run-large.sh` (the same
  runner with `HEADLA_BENCH_SUITE=large`, code in `crates/check/src/bench/large/`) does it on two million rows against
  `bench/large-budgets.json` (issue #525); `.github/scripts/release-baseline.sh` runs both before a release. See `docs/performance.md`.
- The attack scan (issue #501): `.github/scripts/attack-scan.sh` runs OWASP ZAP against a release build it starts itself (`attack_scan*.py`: the
  server, the prepared OpenAPI document, ZAP's plan, the verdict under `.github/attack-scan-rules.txt`); `release-baseline.sh` runs it before a
  release. See `docs/releases.md`, "The attack scan".
- CI: `.github/workflows/ci.yml`; coverage per crate with `.github/scripts/coverage.py`; the merge gate (mutation
  testing of the changed code) with `.github/scripts/merge-gate.sh` (CONTRIBUTING.md, "The merge gate"). Every day
  `.github/workflows/advisories.yml` looks for known faults in the libraries of `main` and the last release and opens an issue for each
  (`.github/scripts/advisories.py`, issue #1510).
- Third-party licences: `.github/licences/` holds cargo-about's configuration (`about.toml`) and template (`about.hbs`);
  `.github/scripts/third-party-licenses.sh` writes `release/THIRD-PARTY-LICENSES.html` from them (`docs/licences.md`).
