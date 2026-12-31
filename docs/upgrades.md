# Upgrades: what a release promises and how the build checks it

People build on Headla's API and keep their data in it. A new version should not break their apps, so a change **only adds** to what the
last release has. The build checks this; nobody has to remember it.

**Before version 1.0** Headla is an early alpha, so this is the aim and not a promise. The build refuses a breaking change today as it will after
1.0, so none happens by accident. When the maintainers decide on one all the same, they change the check for it, and the release notes list it
under "Breaking changes" and say what to do.

## Before you upgrade

Back up right before you install a new version: save the server secret, stop Headla, save the database and the files, then upgrade. The first start of the
new version changes the database, and the way back to the old version is to restore that backup: [backups.md](backups.md#before-an-upgrade) has the
order and the commands to save it, and [Go back on the same server](backups.md#go-back-on-the-same-server) those to return.

## The policy

- **Semantic versioning.** The version is `MAJOR.MINOR.PATCH` (the version of the workspace in `Cargo.toml`).
  A patch fixes. A minor adds. From 1.0 on, only a major version may break.
- **Breaking changes only in a major version, and announced first.** Removing or renaming a route, a parameter or a field of an
  answer, narrowing a type, refusing a value that was accepted, asking for a new required input, making a route need a
  sign-in, dropping or renaming a table or a column: all of these break somebody. A change like this is made in a major version
  only, and it is announced in a release before: the route or field is marked `deprecated` in the OpenAPI document, its answers
  carry the `Deprecation` and `Sunset` headers (RFC 9745 and RFC 8594), and the CHANGELOG says so under "Deprecated". The release
  that removes it lists it under "Breaking changes".
- **The `operationId` of an operation stays.** Generated clients name their methods after it (`roles_list`, see
  [api-names.md](api-names.md#the-root-and-the-server)), so a new ID for an operation that was in a release is a breaking change like a
  renamed route. The IDs are made by a rule (`crates/api/src/http/openapi/operation_id.rs`), so this holds for a change of the rule,
  for a change of a `GET` answer from one thing to a list, and for a new name of a path parameter (`roles_by_id_read`). The API
  compatibility gate compares the IDs with those of the last release.
- **New kinds of things are new registry modules.** A field type, a kind of relation, a sign-in method, a control, a format, a
  layout or a filter operator is added as a module in its folder (see `ARCHITECTURE.md`, "How to add a …"). Adding one never
  changes what the others do.
- **Migrations only add.** A migration creates tables, columns, indexes and constraints. It does not drop or rename a table or
  a column, and does not change the type of a column. A rename keeps the old name working for a major version, as
  renaming a collection or a field already does (the old key answers as an alias): a view with the old table name, or a
  generated column with the old column name, made in the same migration.

## What the build checks

All of it runs in `cargo test --workspace` and in the checks you run before a pull request.

| Check | Where | Fails when |
| --- | --- | --- |
| API compatibility gate | `crates/arch/tests/compat_release.rs`, rules in `crates/arch/src/compat/openapi.rs` | the OpenAPI document of the branch (`crates/api/tests/openapi.golden.json`) removes or renames a route, a parameter or a field, changes an `operationId`, narrows a type or a set of values, drops an answer, or asks for a new required input, compared with `release/openapi.json` |
| Answers of the API | `crates/server/tests/upgrade.rs` | a field of the answers of the last release (`release/answers.json`) is gone or of another kind |
| Migrations only add | `crates/arch/tests/compat_migrations.rs`, rules in `crates/arch/src/compat/migrations.rs` | a migration drops or renames a table or a column or changes the type of a column, without the old name staying and without a `-- headla:breaking` line for a later major version |
| Upgrade test | `crates/server/tests/upgrade.rs` and `.github/scripts/upgrade-test.sh` | after this build's migrations ran on the project of the last release, a table, a column or a row is gone, or the full self-test fails on that project |

Added routes, optional parameters and new fields pass. The OpenAPI document describes routes, parameters and statuses; the
fields of the answers are the shapes of `headla-wire`, so the real answers are recorded too (`release/answers.json`) and
compared field by field.

## The last release

The folder `release/` holds the last release, as it was when it was tagged:

- `version.txt`: its version.
- `openapi.json`: its OpenAPI document.
- `answers.json`: the shape (names and kinds of fields) of what the API answered on its project.
- `fixture.sql`: its project, a dump of PostgreSQL: the demo, and a collection for every field type and every kind of relation
  with items in them. The demo logins of the fixture have the password `fixture-key-alpha-7391`; it is only for this fixture.
- `breaking.txt`: the breaking changes a major version lets through (empty after a release).
- `THIRD-PARTY-LICENSES.html`: the full licence of every Rust crate and bundled file it ships; it goes out with the release
  (see [licences.md](licences.md)).

Cut a release by running `sh .github/scripts/release-baseline.sh` on the commit that is tagged and committing what it writes.
When a migration changed before it was released, `sh .github/scripts/release-baseline.sh --fixture-only` remakes only `fixture.sql`;
the OpenAPI document and the answers of the last release stay as they are. The script refuses any other argument before it runs anything.

## Announcing that a route goes away

A route is deprecated by one row in the table `DEPRECATED` in `crates/api/src/http/deprecated.rs`, next to the OpenAPI
annotations: its method, its path as the document writes it (`/items/{collection}`), when it was deprecated and when it may go
away (seconds since 1970, UTC). Nothing else is edited:

- every answer of the route, a success, an error or a `HEAD`, carries `Deprecation: @<unix time>` (RFC 9745) and
  `Sunset: <HTTP date>` (RFC 8594), added by one layer on the API routes (`crates/api/src/http/middleware/deprecation.rs`).
  The layer compares the row with the route the router matched, not with the address of the request, so a fixed route beside
  it (`/users/me` beside `/users/{id}`) is never marked;
- the OpenAPI document marks the operation `deprecated` and describes both headers on each of its answers.

Run the golden-file `bless` step (see `crates/api/tests/openapi_golden.rs`) so the document change is in the pull request, and
say so in the change log, as the policy above asks: a file `changelog.d/<issue>-<slug>.deprecated.md`, which a release writes under "Deprecated". `crates/api/tests/deprecated_routes.rs` fails when the table and the document name
different routes, or when a route the document marks `deprecated` answers without both headers (for example one marked by
hand in its annotation). The compatibility gate (`crates/arch/tests/compat_release.rs`) also refuses a golden document whose
`deprecated` routes differ from the rows of the table, in either direction.

## Letting a breaking change through

A change that breaks is refused unless all three are true:

1. This is a major version: the version in `Cargo.toml` is raised, so its major is greater than that of `release/version.txt`.
2. The change is listed in `release/breaking.txt`, one line each, written exactly as the gate prints it
   (`removed route GET /items/{}`). A line that no longer names a breaking change is refused, so the list is emptied at the next release.
3. It was announced: the route, parameter or field is `deprecated` in the OpenAPI document of the last release, and the
   successful answers of a route describe the `Deprecation` and `Sunset` headers. A change that cannot be announced in advance
   (a field that becomes required, another `operationId`) needs only the first two.

A migration says on purpose that it breaks with a line `-- headla:breaking 2.0.0` (the major version that does it, after the last
release), and the version in `Cargo.toml` must be at least that major.

## Running the upgrade test

```sh
sh .github/scripts/upgrade-test.sh            # the upgrade test, then the full self-test on the project of the last release
HEADLA_CHECK_RESTORE=release/fixture.sql cargo run -p headla-check -- --full-self-test report.json   # only the second part
```

The second part loads `release/fixture.sql` into the schema of the run before the server starts, so the server's own start runs
this build's migrations on it, and every step of the self-test then works on the upgraded project. It needs PostgreSQL and a
headless Chromium, like the self-test (`HEADLA_CHROMIUM`).
