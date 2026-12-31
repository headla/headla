# Contributing to Headla

Thanks for helping. Bug reports, ideas and pull requests are all welcome.
Everyone taking part follows our [Code of Conduct](CODE_OF_CONDUCT.md).
Security problems go to [SECURITY.md](SECURITY.md), not to public issues.

## How work flows

- Every change starts from an issue. One branch per issue (`issue-<n>-<topic>`).
- Numbers up to about 2100 in the code, the docs and the change log (`#1490`) belong to the tracker used before the first release,
  which is not public. They are not issues or pull requests of this repository.
- Changes are merged by pull request, and only when CI is green.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org)
  1.0.0 (`feat:`, `fix(api):`, `docs:`, `test:`, `refactor:`, `chore:`, `!` before the colon for a breaking
  change); CI and `.github/scripts/check-commits.sh` refuse any other subject. Every commit is signed off,
  and the last commit of a branch says `Closes #<n>`.
- Docs and the change log are updated in the same pull request as the behaviour change they describe. An
  entry of the change log is its own file in [changelog.d](changelog.d/README.md) (`<issue>-<slug>.<section>.md`), not a line of
  [CHANGELOG.md](CHANGELOG.md), so two branches never edit the same lines; a release writes them into it.
  Versions follow [Semantic Versioning](https://semver.org).
- A self-test step is a new file in `crates/check/src/steps/<domain>/` that declares its `AUTO` with
  `crate::steps::auto_step!("name", at, |c, r| { ... })` (it carries its own `run`, and the macro writes the wrapper); no list,
  `plan.rs`, `runner.rs` or test names it. Likewise a kind of thing (a control, a format, a sink) is a file of its registry folder.
- A step that picks an entry of a menu calls `Admin::pick_from_menu(button, entry)` (one that only reads the open menu calls
  `Admin::open_menu(button, list)`): it waits until the page is still, presses the button again when the list did not come or went
  again (never while the list is shown), clicks the entry only while it is on the page, and its answer, when not empty, goes into
  the step's report line, so a page that closes its own menu shows in the report instead of failing one run in many.

## Developer Certificate of Origin (DCO)

Every commit must be signed off, which certifies that you wrote the change or otherwise
have the right to submit it under the project's licences
(https://developercertificate.org). Add the sign-off with:

    git commit -s

Only submit code you wrote yourself or have the right to submit under the project's licence.
Do not submit code, documentation or text copied from other projects or from sources
whose licence is not compatible with FSL-1.1-ALv2 and Apache-2.0 (for example, copyleft
licences such as the GPL).

## AI-assisted contributions

AI tools are welcome. If they helped write your change, say so in the pull request and
name the tool (the pull request template has a checkbox for this). You remain
responsible for the change: review every line, test it, and make sure it does not
reproduce code you have no right to submit.

## Repository settings

Who reviews what (`.github/CODEOWNERS`), how dependencies are updated (`.github/dependabot.yml`) and the protections that
the public repository gets at launch (rulesets, secret scanning, private vulnerability reporting, CodeQL) are described in
[docs/launch-protections.md](docs/launch-protections.md).

## Licence of contributions

Any contribution you submit is licensed under the project's licence, the Functional
Source License, Version 1.1, ALv2 Future License (FSL-1.1-ALv2, see LICENSE.md),
including its grant of the Apache License, Version 2.0 two years after each release,
without any additional terms or conditions.

The licence covers the code, not the name "Headla" and the logo. [TRADEMARKS.md](TRADEMARKS.md) says what they
may be used for, and that a changed version offered to others needs a different name.

## Local setup

- PostgreSQL: `DATABASE_URL` (default `postgres://postgres@localhost:5432/headla`)
- Redis (optional cache): `REDIS_URL` (default `redis://127.0.0.1:6379`)
- Email: run with `HEADLA_MAIL=log` to write messages to the log and to `target/mail-outbox`
  instead of sending them (see `docs/email.md`). TLS settings are in `docs/connections.md`.

A C compiler (`cc`: Xcode's command-line tools on macOS, `build-essential` on Debian and Ubuntu) must be installed:
the TLS crypto provider (`aws-lc-rs`, through `aws-lc-sys`) builds its C part with it. The built binary needs nothing extra.

      rustup target add wasm32-unknown-unknown       # once, for the web admin
      cargo run -p headla                            # REST API plus the web admin at /admin
      cargo run -p headla -- worker                  # only the background job workers (no web server)
      HEADLA_DEV=1 cargo run -p headla -- db reset   # drop and recreate the database, empty (development only)
      HEADLA_DEV=1 cargo run -p headla -- db reset --demo   # the same, with demo content and the demo logins
      cargo run -p headla -- --demo                  # serve with demo content (only into an empty project)
      cargo run -p headla-check -- self-test.json    # needs a headless Chromium (HEADLA_CHROMIUM) and WebKit (below)
      cargo run -p headla-check -- --self-test core.json   # only the core loop (move, act, hud): seconds;
                                                            # `headla --self-test core.json` is the same
      cargo run -p headla-check -- --shards 1 self-test.json   # one step after another (the default follows the cores)
      cargo run -p headla-check -- --only table,user self-test.json   # these steps only, in one process
      HEADLA_CHECK_SHOTS=shots/review-1 cargo run -p headla-check -- self-test.json   # also the review pictures of the steps
      crates/check/repeat-self-test.sh 20            # the self-test 20 times in a row, with the pass count
      cargo run -p headla-check -- --phone           # every screen at 390 px and 768 px: what is wrong, by screen

The full self-test also signs in with WebKit (the step `webkit-session`), on Linux only. It fails when WebKitWebDriver, MiniBrowser
or `xvfb-run` is missing: `sudo apt-get install webkit2gtk-driver xvfb` on Debian and Ubuntu. `HEADLA_WEBKIT_DRIVER` and
`HEADLA_WEBKIT` name another driver and browser (see "Checks" in the [guide](docs/guide.md#checks)).

Build and test from the workspace root: the workspace has one `target/` directory (the
web admin builds into `target/admin-wasm` through the server's build script). Never run
cargo from `admin/` or a crate folder with its own `--target-dir`, and never commit a
`target/` directory (it is ignored). The dev profile writes only the line tables of debug info (a backtrace still names
file and line) to keep builds fast and the directory small; numbers are in
[docs/performance.md](docs/performance.md#build-speed-for-contributors).

A released migration is never edited: a database that already ran it refuses to start. A development database that holds a migration you
changed before it was released has to be reset. A reset leaves the project empty, so
the admin shows the first-run setup; add `--demo` to get the demo content and logins.

A schema change is a new file, named by the time you made it (UTC):
`migrations/<YYYYMMDDhhmmss>_<name>.sql`, for example `migrations/20261205173000_add_tags.sql` (`date -u +%Y%m%d%H%M%S`
prints the time; `sqlx migrate add <name>` names a file the same way). Never pick "the next number": two branches pick the
same one and main cannot set up a database (#297). The files that have a number keep it. The test
`crates/arch/tests/compat_migrations.rs` refuses any other name.

## Where code goes

[ARCHITECTURE.md](ARCHITECTURE.md) is the one description of where code goes: the map of the crates, the layer
rules, "Where code goes" (the domain folders every layer shares, the crates, the standalone crates, the admin layers), the registries with
a "How to add a …" recipe for each, and the size rules. [docs/builder-prompt.md](docs/builder-prompt.md) is the short
form of the rules, for the prompt that drives new work. In short:

- A part useful on its own (an editor, a parser, a picker) is a standalone crate with no dependency on any Headla
  crate; see "Standalone crates" in ARCHITECTURE.md.
- Put server code in the domain folder of its layer (`core/src/<domain>`, `db/src/repositories/<domain>`,
  `services/src/<domain>`, `api/src/<domain>`), and say in the pull request which domain it belongs to.
- Anything that comes in kinds (a control, a format, a filter operator, a mail template, ...) is a
  registry entry (a relation of the data model editor is a recipe, `core/src/model/recipes`): add its module and its admin folder; do not edit a list, enum, match, route or docs page. If
  adding one seems to need an edit to existing code, stop and open an issue for the gap.
- Admin pages go in `admin/src/features/<domain>`; shared components in a group folder of `admin/src/components`;
  the browser is called in `admin/src/platform`.
- A pull request that only moves code passes "The unchanged gate" below.

The web admin lives in `admin/` (Dioxus). `crates/server/build.rs` builds it for
WebAssembly and embeds it in the binary, so a plain `cargo build` is enough.

## Tests

| Level | Where | Runs against |
|---|---|---|
| Unit tests for pure logic | next to the code (`mod tests`) | nothing external; services use the fake repositories |
| Property tests (`proptest`) for parsers | `crates/core/tests`, `crates/db/tests` | nothing external |
| Integration tests | `crates/*/tests/` | real PostgreSQL and Redis, each test in its own throwaway schema and key prefix; no database mocks |
| End-to-end browser self-test | `crates/check` | a real server, headless Chromium, and WebKit for the sign-in session |
| Benchmarks (`criterion`) | `crates/db/benches`, `crates/access/benches` | compiled in CI, run by hand |
| Benchmark suite against budgets | `bench/run.sh` (`crates/check/src/bench`) | a release server process, 100,000 items; see [docs/performance.md](docs/performance.md) |
| Large-table suite against budgets | `bench/run-large.sh` (`crates/check/src/bench/large`) | the same, two million items; run before each release |

- Every bug fix comes with a regression test that fails before the fix.
- `cargo test --workspace` runs everything except the self-test, using your local
  PostgreSQL and Redis (`HEADLA_SKIP_INTEGRATION=1` skips the tests that need them).
  CI runs the same tests against `postgres:16` and `redis:7` containers.
  A few tests start a PostgreSQL server of their own (`crates/testroot/src/cluster.rs`) and pass unrun on a machine without
  PostgreSQL's programs; `HEADLA_PG_BIN` names their folder.
- A statement that reads `pg_stat_activity` says `datname = current_database()`: the view lists the connections of the whole
  server, and the merge gate and the self-test run several databases of one server at the same time
  (`crates/arch/tests/server_activity.rs`).
- Coverage is measured with `cargo-llvm-cov`. CI fails if `headla-core`, `headla-db` or
  `headla-access` drop below 80% of lines.
- The merge gate (below) proves the tests themselves: every function a change touches is mutated, and a mutant that
  no test catches fails the merge.


### The self-test runs in shards

With enough cores (three for each shard, at most four shards) the steps of the self-test run side by side: each shard is a process with
its own server, browsers, PostgreSQL database (`<db>_s1` to `<db>_s3`, made when missing and kept for the next run; shard 0 uses the
database of `DATABASE_URL`), Redis database and folder of files (a temporary one, removed at the end; shard 0 uses the one of the run). The user of `DATABASE_URL` needs the right to create a database; `--shards 1` does not.
The report has the format of a run in one shard. So a step may not count on what an earlier step left behind:

- a browser step starts on the start page, in a window of 1280 by 800, with nothing remembered but the session;
- a step makes the rows it needs (`Target::on_articles`, `Target::on_tokens`), and `headla-check --only <step>` shows that it passes alone;
- steps that do need each other are named in `TOGETHER`, and steps that save project settings in `PINNED`, both in
  `crates/check/src/shards/split.rs`. A new step needs no line there.

`--shards` takes a number from 1 to 4. `--shards` and `--only` belong to the full self-test: every other mode refuses them, and `--only`
with `--url` refuses a step that needs the server in the process. When a shard was killed, crashed or left no report that can be
read, a note of the report says how it ended.

After a change to the shards, run the whole self-test in four shards and in one, which must pass the same steps (about 30 minutes on
12 cores). The runners of CI are too small for it, so it is the one ignored test CI leaves out; `.github/workflows/shards.yml` runs
it every week on the runner that the repository variable `SHARDS_RUNNER` names:

    cargo test -p headla-check --test shards -- --ignored --nocapture four_shards

### Layout faults are found by the self-test

The step `layout-faults` (`crates/check/src/steps/ui/faults/`) opens every screen, and some panels, at 1440 px and 390 px and measures
what a person would see: the controls of one table row, toolbar or form row are as high as each other (1 px of difference is allowed) and
centred on one line; the columns that say they are of one kind have one width; a block starts where the labels above it start; no text is
cut off or on a second line of a button or cell; no text shows a raw key, `…` after a space, `undefined`, `null` or `[object`. Each fault names
the screen, the element and the numbers. Mark what the check cannot know in the markup:

- `data-col-kind="action"` on the headers of columns of one kind (the same kind has the same width);
- `data-align-with="<selector>"` on a block that has to start where another element starts;
- `data-align-row-end` on a block of a row that wraps: on a row of its own it has to end where the row above it ends;
- `data-layout-ok="<rule>: <reason>"` to turn one rule (`rows`, `columns`, `align`, `cut-off`, `wrap`, `text`) off for an element and what is
  in it, when the look is meant (several rules are separated by `;`). A rule is never turned off without a reason.

A test page with a fault of each rule has to fail, and a clean block has to pass, so the check cannot pass a page whatever it looks like.

## Security

- No `unwrap`, `expect` or panics outside tests. Library crates return typed errors (`thiserror`).
- SQL only through sea-query or bound parameters. The few statements sea-query can't
  build (roles, policies, schemas) live in `crates/db/src/ddl.rs` and only take names
  that were validated and quoted.
- Input is validated at the edge (extractors and DTOs in `crates/api`), with the rules
  in `headla-core` and the services.
- Permissions are checked in the API (`headla-access`) and enforced again by PostgreSQL
  row-level security. Requests run as `headla_anon` or `headla_authenticated`, never as
  the table owner.
- Secrets (passwords, tokens, signing keys) are never logged, and errors sent to clients
  never expose internals.
- Changes to authentication, sessions, access control, input parsing, errors, logging, email,
  encryption or connections follow the standards in [docs/standards.md](docs/standards.md). The pull
  request names the sections it follows (for example "RFC 9457 section 3.1, OWASP Session Management
  Cheat Sheet 'Session Expiration', ASVS V7.4.1") and the rows of [docs/asvs.md](docs/asvs.md) it changes.
  A row becomes "met" only with a code path and a test that show it (`crates/core/tests/standards_docs.rs`
  checks the paths and test names). A change that closes an issue which an open row names says in that row what is true now; the same test
  fails when the change log says that the issue is done. Read the standard itself, not a summary of it. A gap you find and do
  not fix gets its own issue that quotes the section.
- A test that comes from a standard says so in its name or its comment (`codes_match_the_rfc_6238_test_vectors`).
- `cargo deny check` (licences, advisories, sources) and `cargo audit` must pass. `.github/workflows/advisories.yml` repeats the
  advisories every day for `main` and the last release and opens an issue for a new fault; [SECURITY.md](SECURITY.md) has the
  times for its repair.

## Dependencies

- Every external dependency is pinned to one exact version (`serde = "=1.0.228"`),
  GitHub Actions to a commit SHA, CI container images to a tag plus digest, and the
  Rust toolchain in `rust-toolchain.toml`. `.github/scripts/check-pins.sh` checks all of it.
- Vendored files are pinned by version and SHA-256, and a test fails when one changes without its
  record: axe-core (`crates/check/src/axe.rs`) and the Lucide icons (`admin/assets/lucide/VERSION`,
  [docs/lucide.md](docs/lucide.md) says how to update them).
- Add only well-maintained crates whose licences pass `cargo deny`. A new licence goes into `deny.toml` and `.github/licences/about.toml`
  together, and a bundled third-party file comes with its licence file, both named in `NOTICE`
  ([docs/licences.md](docs/licences.md)).
- Upgrade one dependency per pull request, with a CHANGELOG note.

## Code quality

- `cargo fmt`; `cargo clippy --workspace --all-targets -- -D warnings`.
- Files stay at 300 lines or fewer, tests included, and functions under about 50
  (`clippy::too_many_lines` with threshold 60 is denied). The architecture tests in `crates/arch`
  check the file size, so a new file over the limit fails; no file is an exception.
- Every module starts with a `//!` line (checked by `crates/arch`); public items have doc comments.
- Logs are structured `tracing` events.
- No N+1 queries: related rows are loaded in one query per relation.
- Multi-step changes run in one transaction (a change and its activity entry commit together).

## Before opening a pull request

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo deny check
    .github/scripts/check-pins.sh
    .github/scripts/check-commits.sh               # commit subjects, Conventional Commits
    cargo test --workspace
    cargo run -p headla-check -- self-test.json
    sh .github/scripts/upgrade-test.sh
    .github/scripts/merge-gate.sh                  # see "The merge gate"

`upgrade-test.sh` is the upgrade test (see "Upgrade safety" below): this build's migrations run on the project of the last
release, and the self-test runs on the result. The merge gate runs last, once the others pass.

## The merge gate

The checks above prove that the code builds and that its tests pass. They do not prove that the tests are any good: the
same change writes the code and its tests, so a test that cannot fail would merge unnoticed. `.github/scripts/merge-gate.sh`
proves it on every merge: the local pre-merge check runs it after the other checks pass, and so does the `Merge gate
(mutation testing and baselines)` job of CI when CI runs.

**Mutation testing of the changed code** (`cargo-mutants`): only the functions the change touched since the merge base with
`main` are mutated (`--in-diff`); new files that are not committed yet count as changed. Each mutant (a `*` turned into `+`,
a body replaced by a default value, ...) is built and the tests of its crate run. A mutant that no test catches
**survives**, and a mutant whose tests never finish **times out**; either fails the gate with its file, line, column and change.
A mutant that no test can tell apart from the code (an equivalent mutant) is listed in `.github/mutants-equivalent.txt`
with its line and a reason, one entry `<file>:<line>: <change> # <reason>`; an entry excuses one mutant only, so when the same change
stands twice on that line it names the column too, `<file>:<line>:<column>: <change> # <reason>`. An entry without a line or a reason, or one that matches
more than one mutant, fails the gate, and so does a result line the gate cannot read or a count that differs from `outcomes.json`. The file is
reviewed like code (CODEOWNERS). Prefer a test that catches the mutant. Code that only the browser self-test proves (`admin/`,
`crates/check`) and the test support crates are not mutated.

A mutant that does not compile is **unviable**: it proves nothing, so the report gives their share, and a changed function with
unviable mutants only fails the gate by name (issue #1149). When no mutant of it can compile, it is listed in
`.github/mutants-unviable.txt` with a reason, one line `<file>: <function> # <reason>`, reviewed in the same way. Two things keep such
functions rare. `cargo-mutants` knows `Result` by its name only, so in the scratch copy of a changed file the gate names an
alias of it in a return type (`ApiResult<T>`) `Result` (`merge_gate_aliases.py`): bodies such as `Ok(())` and `Ok(true)` are tried, and
the report names the function as the source does. A private alias counts in its own file only. The gate does not do
this for a function in a module written in the file (`mod x { ... }`): it is tried with bodies that do not compile and fails the
gate by name, so move such a module to a file of its own. And `.cargo/mutants.toml` gives an error that every function with a `Result`
is tried with, since many answer a type without a default value; `crates/arch/tests/merge_gate_error_value.rs` fails when that
error is lost or no longer compiles.

The mutants never touch the working tree: the gate copies the tree (tracked files and new ones git does not ignore) to a
scratch folder in the target directory, `merge-gate-tree-<id>`, and runs `cargo-mutants` there, so a run that is stopped
part-way (a closed connection to the build machine, a kill) leaves every file as it was. The copy stays between runs: the
next run writes again only the files whose bytes differ from the tree (a mutant a killed run left there among them), so
cargo rebuilds only what changed. Only one gate run works on a checkout at a time: a second one fails and names the process
of the first. That lock ends with the gate process itself, so a process a test started (a database server, for example)
never keeps it. `cargo-mutants` runs in a process session of its own, recorded in `merge-gate-tree-<id>.pid` before it
starts; when it ends or the gate is interrupted (Ctrl-C, SIGTERM, a closed connection) the gate stops every process of that
session, test runs in their own process groups too. A gate killed outright leaves its session to the finish step,
`python3 .github/scripts/merge_gate.py stop-left`, or to the next run, which stops it before it touches the copy. A file of the tree that still
holds a `cargo-mutants` change (its marker comment in a mutated line) fails the gate before anything runs; restore it
with `git checkout -- <file>`.

`cargo-mutants` finds files by the `mod` lines it reads in the source, and those of a registry folder are generated. So the scratch
copy of a file that includes such a list gets the `mod` lines of the folder too, switched off with `#[cfg(any())]`: the tool reads them,
the compiler does not (`merge_gate_registries.py`, issue #1159), and the architecture tests leave the line out when they run in the copy. A changed file that the tool still does not reach fails the gate by name
(`merge_gate_reach.py`): no `mod` line names it, or its folder is generated in a way the gate cannot read (the build script has to name
the list and, next to it, the folder). A file without a function body and a module under `#[cfg(test)]` are no fault.

Several mutants are tested at the same time (`merge_gate_jobs.py`, at most 4 jobs). Each job works in a further copy of the
scratch copy, in `merge-gate-tree-<id>.jobs`, with a target folder of its own (only the builds of crates from
outside the workspace are shared), and with a database of its own beside the one
of `DATABASE_URL`, or beside the default one when it is not set (`<name>_gate_1` and so on, made with `psql` and kept for
the next run), because all projects of one database share its `auth` functions. When these databases cannot be made, the
gate runs one job and says so. The copies go when the run ends. A job needs 4 cores and 8 GB of free disk (16 GB
when the change touches `crates/server`); with less the gate takes fewer jobs, down to one, and the report says how many
ran and why. A change with fewer than 20 mutants runs in one job, in the scratch copy itself and with the shared target
folder, because each of several jobs first builds every crate of the workspace. `HEADLA_GATE_JOBS=<1 to 4>` sets the number by hand, without the check of the disk. A run that met a full disk
fails: its builds and tests prove nothing.

A mutant whose own crate cargo did not compile is no result: cargo took an earlier build, and the tests ran on the unchanged
code. The log of each mutant tells (`merge_gate_compiled.py`, issue #1233). The gate names such a mutant as "not compiled", counts it neither as
caught nor as survived, and fails. Remove the builds of that crate (`cargo clean -p <crate>`), then run the gate again.

The figures (mutants tried, caught, unviable, timed out and survived, each failing mutant by name) go to
`shots/merge-gate/report.md`; each run first removes the report of the previous one, and a check that cannot run fails the
gate with its reason. `python3 .github/scripts/merge_gate.py pr-body shots/merge-gate PR.md` puts the report into a pull
request text, and `merge_gate.py require-figures PR.md` stops a merge whose text lacks it. The gate's checks are a registry:
each is one module in `.github/scripts/merge_gate_stages/`. The baselines stage (`baselines.py`, issue #629) compares
every `crates/arch/baselines/*.txt` with its copy at the merge base: a new line, a raised `, <n> times` count or a raised
`total: <n> lines` fails the gate with the file and line (a new baseline file is all new lines), so a baseline only
shrinks; `crates/arch/tests/merge_gate_baselines.rs` holds its tests. `cargo-mutants` is pinned to an exact version in
`.github/scripts/gate-tools.sh`, which installs it (the gate's tests in `crates/arch` need it too); `check-pins.sh` holds CI
to the same version and refuses a CI job that runs the gate or the workspace tests without installing it. `crates/arch/tests/merge_gate_planted.rs` runs the gate on planted repositories: a test that asserts
nothing has to fail it through a surviving mutant; `merge_gate_aliases.rs` does the same for a function that returns an alias of
`Result`, and `merge_gate_unproven.rs` for a function none of whose mutants compiles.

## The architecture tests

`crates/arch` holds tests that read the source tree and check its structure: a file has at most 300 lines
and opens with `//!`; a crate depends only on the crates the allowed table names; `api` names no SQL
(`sqlx`, `sea_query`, `headla_db`), `services` no HTTP (`axum`) and no `sqlx::query`, `core` no async
runtime, database or process environment; environment variables are read only under
`crates/server/src/config` (and in build scripts, tests, `testkit` and `crates/check/src/env.rs`); test files in
`src/` are named `*_tests.rs`; folders are domains; every control and format is complete (server module, admin module,
gallery entry and a heading in the generated `docs/reference` page, see "How to add a …" in ARCHITECTURE.md); every
`t!("key")` of the admin is in `admin/locales/en.ftl`, every key of that file is used, every language file has every key and no
component writes a text literal (`hardcoded_text`; the baseline only shrinks); a page of `docs/` that the website publishes names no
issue number, no internal decision and no test as evidence (`published_docs`, which lists the pages that are not published); every key purpose, library and `md5` call has its row in
`docs/security/cryptography.md` (`cryptography`); no block of 50 tokens over 6 lines is copied
(`duplication`: a new or grown copy fails; take the shared part into one helper or component); a message quotes a text the client sent
only through `headla_core::items::told`, which cuts it (`sent_texts`; what need not be cut is in `sent-texts-known.txt`, with its function and the reason); ARCHITECTURE.md, this file
and the builder prompt agree. Run them with `cargo test -p headla-arch`.

A rule the code does not meet yet has a **baseline** file in `crates/arch/baselines/<rule>.txt` that lists today's
offenders; a rule that is met has no file. The test fails for an offender that is not on the list, so new code has to
meet the rule, and it fails for a listed entry that no longer offends, so the list can only shrink. When you fix an
offender, delete its line. Never add a line to make a test pass; fix the code, or open an issue if the rule is wrong.
No layer rule has a baseline left; ARCHITECTURE.md, "Baselines", names the ones that remain.

`crates/api/tests/openapi_golden.rs` compares the generated OpenAPI document with the checked-in
`crates/api/tests/openapi.golden.json`. After a deliberate API change, update the file in the same pull
request with `cargo test -p headla-api --test openapi_golden -- --ignored bless`; the diff shows the
reviewer exactly what changed in the public API.

The API reference (`docs/reference/api.md` and `api-<part>.md`) is written from that golden file and the example requests in
`crates/arch/api-examples/`, not from `release/openapi.json`, which stays the document of the last release. After an API change write it again with
`cargo test -p headla-arch --test api_reference -- --ignored bless`; a route whose body has no example fails the test.

A new route also gets one line in `crates/server/tests/access_matrix.table` (issue #1375): the status each of the seven kinds of caller
gets, taken from the documented access rule and not from what the server answers, and a body the route accepts. `crates/arch/tests/access_matrix.rs`
refuses a route without a line, and `crates/server/tests/access_matrix.rs` sends every line as every caller. A cell where the server
differs from the rule (`403(404)`) needs "known fault (issue #<number>)" in the comment above its group, and a route open to everyone (one
that asks nobody who they are, or whose line stands in the group "Open to everyone") also stands in the list of
[the access rules](docs/security/sessions-and-authorization.md).

A route that takes the ID of an object also gets a line in `crates/server/tests/object_ids.table` (issue #1376), with a `<name>` in the
place of each ID, in the path and in the body: `object_ids.rs` sends it with the ID of another person's object and with a missing one, which have to answer alike and
change nothing, and with the caller's own, which has to work. A route whose ID no line tries fails that test. A known fault is marked with its
issue and what is wrong (`own! #<number>: changed <table>`), and `docs/asvs.md` names the issue; any other fault of the line still fails.

A handler's `#[utoipa::path]` names everything the handler reads (issue #562): its body (`request_body = <shape>`, a
`headla-wire` shape or a DTO with `ToSchema`; `crate::http::openapi::Object` for a project's own fields), the items query
(`crate::http::openapi::ItemQueryParams` when it hands the whole query on; `SortParams` and `PageParams` when it reads
only `sort` or `limit`, `offset` and `page`), `?preview` (`Preview`), any other query parameter it reads through `RawQuery`
(a `<Feature>QueryParams` struct with `IntoParams` in the feature's `dto`, fixed values as an enum, like `JobQueryParams`), the token (`security(("bearer" = []), ())`), and a schema
for each success answer. A system route names the `headla-wire` shape it sends (issue #718): `body =
crate::http::openapi::Data<Shape>`, `List<Shape>` for a list, `Listed<Shape>` for a counted list; give the shape
`#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]`, and describe an answer a handler puts together from several shapes
in `crates/api/src/http/openapi/answers.rs`. Only item and file routes, whose fields are the project's own, answer with the
untyped `ItemData` or `ItemsListed`. `crates/api/tests/openapi_answers.rs` fails for a system route with an untyped answer, and
`crates/api/tests/system_answers.rs` checks real answers against the described shapes, and the request helpers of the API tests of
`headla-api` and `headla` check every JSON success answer they read with `headla_testkit::http::conform::Documented` (#829); a test that reads raw
socket bytes or only headers says so at its reader. The error answers, the token
scheme, the problem details and the `operationId` are added for every route by `crates/api/src/http/openapi/complete.rs`; do not repeat them.
`crates/arch/tests/openapi_inputs.rs` fails for a handler whose annotation leaves out what it reads, and
`crates/api/tests/openapi_inputs.rs` fails for a handler that is not listed in `ApiDoc` and for a free-form body on a route
whose body has a known shape. A body with a known shape names its required members, and
`crates/api/src/model/body_schema_tests.rs` holds each model parser to the smallest body its schema allows.

## Upgrade safety

After a release people build on the API and keep data in it, so a change only adds. [docs/upgrades.md](docs/upgrades.md) holds
the policy and the checks; in short:

- **Semantic versioning.** Breaking changes only in a major version (before 1.0 this is the aim, see [the page](docs/upgrades.md)), announced a release before with the `Deprecation` and
  `Sunset` headers and a `deprecated` mark in the OpenAPI document, and listed in `release/breaking.txt` and in the CHANGELOG
  under "Breaking changes". A new kind of thing (a field type, a kind of relation, a sign-in method, a layout) is a new registry
  module and never changes the others.
- **API compatibility gate** (`crates/arch/tests/compat_release.rs`): the OpenAPI document of your branch is compared with the
  one of the last release in `release/openapi.json`. An added route, an optional parameter or a new field passes; a removed or
  renamed route, parameter or field, a changed `operationId`, a narrowed type or a new required input fails.
- **Migrations only add** (`crates/arch/tests/compat_migrations.rs`): a migration that drops or renames a table or a column, or
  changes the type of a column, fails, unless the old name keeps working in the same migration (a view or a generated column)
  or the migration says `-- headla:breaking <next major version>`.
- **Upgrade test** (`crates/server/tests/upgrade.rs`, `.github/scripts/upgrade-test.sh`): the project of the last release
  (`release/fixture.sql`) gets this build's migrations, nothing may be lost, the answers keep every field they had
  (`release/answers.json`), and the full self-test runs on it (`HEADLA_CHECK_RESTORE`).
- `sh .github/scripts/release-baseline.sh` makes the files of `release/` when a release is cut, after the benchmark suites and the
  attack scan passed ([docs/releases.md](docs/releases.md#the-attack-scan)).
  `sh .github/scripts/release-baseline.sh --fixture-only` remakes only `release/fixture.sql` (when a migration changed before it was released).
- A pushed version tag builds the binaries, the container image and the GitHub release (`.github/workflows/release.yml`);
  [docs/releases.md](docs/releases.md) says how to cut a release.

## The unchanged gate

A pull request that only moves, renames, splits or reshapes code must leave behaviour unchanged. It
passes when all of these hold:

1. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo deny check`
   and `.github/scripts/check-pins.sh` pass.
2. `cargo test --workspace --locked --no-fail-fast` passes, and the number of tests is not lower than on
   `main` (count them with `cargo test --workspace -- --list 2>/dev/null | grep -c ': test$'`). A test is
   never weakened or deleted to make it pass.
3. The architecture tests pass (`cargo test -p headla-arch`) and no baseline file gained a line.
4. The OpenAPI golden file is unchanged (`git diff main -- crates/api/tests/openapi.golden.json` is empty).
5. The migrations and the admin WASM are unchanged: no migration file differs, and the compressed WASM
   grew by no more than 2 %. Build (`cargo build -p headla`), then measure on `main` and on the branch
   and compare:

       python3 .github/scripts/gate.py measure /path/to/main-size.json     # on main
       python3 .github/scripts/gate.py measure /path/to/branch-size.json   # on the branch
       python3 .github/scripts/gate.py compare /path/to/main-size.json /path/to/branch-size.json
6. The self-test passes: `cargo run -p headla-check -- self-test.json`.
7. The screenshots look the same at 1440, 768 and 390 px, light and dark. Take the pictures on `main` and on the branch, each after
   `HEADLA_DEV=1 cargo run -p headla -- db reset --demo`, and compare the folders:

       cargo run -p headla-check -- --screenshots /path/to/main-shots     # on main
       cargo run -p headla-check -- --screenshots /path/to/branch-shots   # on the branch
       cargo run -p headla-check -- --compare /path/to/main-shots /path/to/branch-shots

   `--compare` holds the pictures against each other by name, size and pixel, and exits 0 only when they
   are equal. Places that show something made fresh on every run (a date, a clock, "2 days ago", an id, the
   address of the test server with its port) are left out; they are listed in a `<name>.mask.json` next to
   each picture. For the moment of each picture, every animation that loops without end is paused at its
   start and the focused field draws no text cursor, so two runs of one build compare equal.

CI runs the architecture tests and the OpenAPI golden test in their own job (`architecture`), next to the
format, lint, test, self-test and dependency jobs.
