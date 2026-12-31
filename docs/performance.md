# Performance: what is measured, what the numbers are, how to repeat them

Speed and a small memory footprint are among the reasons to choose Headla, so they are measured by a suite in the repository
(`headla-check --bench`, run with `bench/run.sh`) and held to budgets (`bench/budgets.json`). A change that makes the server slower, bigger or
hungrier fails the run when it is more than 10 % over a budget, so it is caught in review and not in production.

## Run it

```sh
bench/run.sh                 # builds the release server and the runner, runs the suite, prints the table, writes bench.json
```

It needs PostgreSQL (`DATABASE_URL`, or the file in `DATABASE_URL_FILE`) and, for the first-paint number, a headless Chromium (`HEADLA_CHROMIUM`; without it that one number
is left out and the run says so). It takes a few minutes after the build. It exits 1 when a number is more than 10 % over its budget. The
build and the run have the lowest priority (`nice -n 19`), and only one runs at a time (a lock folder; `HEADLA_BENCH_LOCK` moves it).
`HEADLA_BENCH_GUARD` can name a command that is put in front of both, for example one that limits their memory.

| Setting | Default | |
|---|---|---|
| `HEADLA_BENCH_ITEMS` | 100000 | posts in the data set |
| `HEADLA_BENCH_CONCURRENCY` | 8 | clients that send requests one after the other |
| `HEADLA_BENCH_SECONDS` | 5 | how long each scenario runs |
| `HEADLA_BENCH_BIN` | the release build | a server binary to measure instead |

## What is measured, and how

The server is a process of its own (`headla serve`, a release build, workers on, no rate limit) on a throw-away PostgreSQL schema, with
Redis as in production. The data set is made through the API (three collections and two many-to-one relations) and filled with SQL:
20 teams, 1,000 authors and 100,000 posts, each post with a title, a status, a number, a body of about 550 characters and an author;
the planner has its statistics. The only index at first is the one on `id`; the suite makes the one it measures with (see `list`). A post is read deeply as `title,author.name,author.team.name`: two relation
levels.

| Number | How |
|---|---|
| p50, p95, p99 and throughput of each scenario | 8 clients, each sending one request after the other for 5 seconds, over kept connections (real HTTP); the latency of every request is kept, so the percentiles are real; 40 requests first to warm up, not counted |
| `list_scan` | `GET /items/bench_posts` with a filter on `status`, sorted by `-views`, 20 to 39 items a page, 2,000 different pages, while the only index is the one on `id` (PostgreSQL reads and sorts the whole table for each request) |
| `list` | the same requests after `POST /indexes/bench_posts` with `{"fields": ["status", "views"]}`, made through the API like any other change |
| `list_index_ratio` | the p95 of `list` over the p95 of `list_scan`: a tenth or less |
| `read` | one item by id, spread over all 100,000 |
| `deep` | one item with `author.name` and `author.team.name` |
| `create`, `update` | `POST` and `PATCH` of one item (a transaction, an activity entry, and the cache cleared) |
| `search` | `?search=topicN` over the text columns, 4,000 different searches |
| memory at rest | resident memory (RSS, `ps`) of the server process, 3 seconds after its first answer |
| memory at the peak | the largest RSS seen (every 200 ms) while all the scenarios ran |
| start-up | from starting the process to the first answer of `/server/health`, on a new schema (so it includes the migrations and the demo content) |
| binary | the size of the `headla` release binary, with the admin built in |
| admin download | the WebAssembly, CSS and JavaScript the admin asks for, each compressed with `gzip -9`, added up. The server itself does not compress: a reverse proxy does, set up as [the examples](connections.md#behind-a-reverse-proxy) show |
| first paint | the first contentful paint of the sign-in page in a cold headless Chromium, and until the form is there |
| ID types | after the load: 100,000 rows inserted into a collection with random UUID keys (v4) and one with time-ordered UUID keys (v7), keys made by Headla's key generator, 1,000 rows a statement; the time it took and the size of the primary key index after (no budget) |

Reads vary the page, the id or the word with the request number, so most of them reach PostgreSQL and are not answered by the cache. A scenario
whose requests fail (more than 1 %) fails the run.

## The first numbers

Headla 0.1.0, release build, an Apple M5 laptop (10 cores, 16 GB), macOS, PostgreSQL and Redis on the same
machine, 100,000 posts, 8 clients, 5 seconds a scenario. The machine slows when it is hot, so another run differs by a few percent; the budgets are
about 1.5 times the numbers below.

| Number | Value | Budget |
|---|---|---|
| Server binary (admin included) | 36.1 MB | 45 MB |
| Start-up until the first answer | 0.99 s | 2 s |
| Memory at rest (RSS) | 45.0 MB | 60 MB |
| Memory at the peak of the load (RSS) | 47.6 MB | 70 MB |
| Admin WebAssembly, gzip | 1,674 KB | 2,000 KB |
| Admin CSS, gzip | 14.9 KB | 20 KB (now 40 KB) |
| Admin JavaScript, gzip | 11.5 KB | |
| Admin download in all, gzip | 2,046 KB | 2,400 KB |
| Admin first contentful paint (cold) | 53 ms | 150 ms |
| Admin sign-in form ready (cold) | 128 ms | |

| Scenario | p50 | p95 | p99 | Requests a second | p95 budget |
|---|---|---|---|---|---|
| read one item | 1.75 ms | 2.03 ms | 2.29 ms | 4,503 | 5 ms |
| deep read, two relation levels | 2.42 ms | 2.78 ms | 3.04 ms | 1,565 | 12 ms |
| create | 7.05 ms | 8.18 ms | 17.3 ms | 760 | 18 ms |
| update | 6.30 ms | 8.28 ms | 9.28 ms | 687 | 18 ms |
| list, filter and sort, no index (`list_scan`) | 129 ms | 745 ms | 1,320 ms | 36.7 | 1,200 ms |
| list, filter and sort, with the index (`list`) | 1.79 ms | 7.18 ms | 12.1 ms | 2,564 | 12 ms |
| search | 50.6 ms | 119 ms | 144 ms | 125 | 200 ms |

What the numbers say: reads of one item and writes are a few milliseconds and the memory stays under 50 MB. A list with a filter and a sort
scans the whole table while the collection has no index for it (745 ms at the 95th percentile), and takes 7 ms with an index on the two
fields: about 100 times faster (`list_index_ratio` 0.01, budget 0.1). An index of this kind does not help a search (`?search=`) for a part
of a word; the searched text fields have an index of their own for it (see [the data model](data-model.md#indexes)).

## Two million rows

Projects with large catalogues have tables of about two million rows. `bench/run-large.sh` runs the suite on such a table: the same
server and data model, filled with 2,000,000 posts (20 teams, 1,000 authors; `VACUUM (ANALYZE)` after the fill, as autovacuum would leave
it), an index on `status` and `views` (`POST /indexes`) and one on `author` (the field's index option), made through the API. The data is
the same on every run (`generate_series`, no random values). It holds to `bench/large-budgets.json`, and `.github/scripts/release-baseline.sh`
runs it, after the suite above, before a release is cut: a number more than 10 % over its budget stops the release.

| Number | How |
|---|---|
| `large_list` | the first page (25) of `status = published` and `views <=` a bound that moves with each request, sorted by `-views` |
| `large_count` | the same filter with `limit=0&count=all,matching`: two exact counts |
| `large_estimate` | the same with `count=estimate`: the planner's estimate, planned as the caller |
| `large_deep` | a page half way down the list (after 666,000 rows) by cursor (`after=`) |
| `large_deep_offset` | the same depth by `page=` (an `OFFSET`), for comparison; no budget |
| `large_admin_list` | what the admin's content list asks for: a page of every field, pages 1 to 2,000, and `count=matching` (one count when nothing is searched or filtered) |
| `large_admin_page_ms` | the admin's content list itself: a headless browser signs in and opens the list of the posts three times; the time from the start of each page load until the first frame painted with its rows (starting the admin, its requests and drawing the rows), the slowest of the three |
| `large_export_ms`, `large_export_rss_mb` | `/export/bench_posts?format=csv` of 100,000 rows, three times: the slowest, and how much the server's resident memory grew while they ran |

On a server (Linux, AMD EPYC 7B13, 32 cores, 66 GB, 20 December 2026), release build, 8 clients, 5 seconds a scenario.
Other jobs ran on the machine; the export took 1.0 s and 1.9 s in two runs.

| Scenario | p50 | p95 | p99 | Requests a second | p95 budget |
|---|---|---|---|---|---|
| first page, filter and sort on the index | 3.30 ms | 4.55 ms | 10.7 ms | 2,194 | 10 ms |
| exact counts (`all`, `matching`) | 339 ms | 683 ms | 707 ms | 21.0 | 1,200 ms |
| estimated count | 2.56 ms | 3.51 ms | 4.21 ms | 3,034 | 8 ms |
| deep page by cursor | 2.74 ms | 4.14 ms | 4.84 ms | 2,738 | 10 ms |
| deep page by page number | 8,800 ms | 8,825 ms | 8,825 ms | 0.91 | |
| the admin's content list | 120 ms | 199 ms | 206 ms | 60.8 | 350 ms |

| Number | Value | Budget |
|---|---|---|
| Export of 100,000 rows as CSV (slowest of 3) | 1,857 ms | 3,000 ms |
| Memory the export added to the server | 8.9 MB | 15 MB |
| The admin's content list painted with its rows (slowest of 3; measured in a later run the same day) | 310 ms | 600 ms |
| Filling, settling and indexing two million posts | 277 s | |

What the numbers say, and what was changed for them:

- **Deep pages.** A page by number makes PostgreSQL read and drop every row before it: half way down two million rows that is 8.8
  seconds. `after` pages by cursor (keyset): the rows after the last one of the page before, found by the index, so a deep page costs what
  the first page costs (4 ms). See [the names of the API](api-names.md#pages-by-cursor).
- **Counts.** An exact count reads every row it counts: 0.3 to 0.7 s for two counts of two million rows. `count=estimate` reads the
  statistics instead (3.5 ms). The admin's content list asked for `all` and `matching`, two counts of the whole table when nothing is
  searched or filtered, where both are the same; it now asks for one (310 ms at the 95th percentile before, 199 ms after).
- **Export.** The export reads a thousand rows at a time by cursor (fewer when they link very many or very large items) and sends each batch before it reads the next, so the server's memory
  grows by a few megabytes whatever the size (9 MB for 100,000 rows of 6 MB). The first runs took 14 seconds: a sort by the key was written
  `ASC NULLS FIRST`, which the primary key index cannot give, so each batch sorted the rest of the set. The key is never null, so it is now
  sorted the way its index reads it (1 to 2 seconds).

## The time limit of a query

Headla has eight connections to PostgreSQL for people, API tokens and its own work. A few slow queries at once, such as a search or a sort over a large collection without an
index, could hold all of them and keep every other request waiting. So PostgreSQL ends a query that a request started after 30 seconds,
also one that only waits for another transaction to give a table or a row free. The
request gets a `503` with the code [`REQUEST_TOOK_TOO_LONG`](problems.md#request_took_too_long), its change is not saved, and the connection
serves the next request.

`HEADLA_QUERY_SECONDS` sets another limit, in whole seconds from 1 to 86,400. A value that cannot be read stops the start. The limit is for
one query, not for the whole request. It counts for everything a request reads and writes: items, sessions, people, roles, settings and
every list.

**Callers who are not signed in** have two connections of their own, and a query of theirs ends after 10 seconds, or at the limit you set when
that is shorter. Everybody may send their queries, as many as they like, so their slow ones keep only other visitors waiting: a visitor who finds none
of the two free waits up to 5 seconds and then gets a `503` with the code [`TEMPORARILY_UNAVAILABLE`](problems.md#temporarily_unavailable). A query whose client goes
away keeps its connection until it ends. The look-up of a token is not the request of a visitor. A filter
holds at most 200 conditions ([queries.md](queries.md#filters)), so no single query asks for thousands of comparisons.

Each query of a [scheduled change](revisions.md#after-a-stop-or-an-error) of an item has the limit too, though a job makes it: a change that
waits for a row would hold up the others.

**Signing in** has two more connections, which the queries of visitors cannot take. However slow these are, a person who is signed out can still sign
in, with a password, a code or a provider, reset a password and do the first set-up, and a session is still renewed and ended.
In the other direction, many sign-ins at once wait for one another and keep nobody from reading. A query of a sign-in also ends after 10 seconds. The same holds
for what these save: the new password, the first administrator and the account of a person who signs up with a provider.

These keep the time they need: the migrations, the other background jobs, and a change of the data model with its index builds. A many-to-one
that becomes a one-to-one is such a change, with its check for items that share a target; the preview of it changes nothing and has the
limit. The rebuild of the row-level security policies after a change of the permissions keeps its time too: that change is saved already,
and has to reach every table. One rebuild of a server runs at a time and the others wait without a
connection; the next one then does the work for all that wait.

The changes of the permissions and of the data model take turns. A change of the permissions waits while a change of the data model is under
way, and also while a rebuild waits for a table in use, for example behind one long write. Those of a server wait for their turn without a
connection; only the one whose turn it is holds one. A change that the policies are made from (a grant, a row policy, a deleted role or access
policy, a collection, a deleted field, a relation, an import of the data model) goes on when its client goes away: it is saved or refused as if the client
had waited, and what is saved always reaches the policies. Every other change of who may do what (a role, an access policy and the roles it
is attached to, a new or deleted person, the roles and the status of a person) and the renaming of a key go on in the same way: once such a
change is saved, the cache is cleared and the other instances are told. Any other change whose client goes away is undone, unless its commit has begun, and
keeps its turn until PostgreSQL has ended it. When its turn does not come within the limit, or the rebuild before it then takes longer
than the limit, a change of the permissions gets the `503` and is not saved.

An export (`/export/{collection}`, `/files/export`) reads a thousand rows at a time, and one read may take as long as it needs; only its wait
for a lock has the limit. The exports of a server take turns, so slow ones never hold more than three of the eight connections. The exports of
callers who are not signed in take turns among themselves, one at a time on their two connections, and one read of theirs ends after 10 seconds. A turn is
one batch (a thousand rows, fewer when they link very many items), and an export waits for the next one without a connection. One that gets no
first turn within 10 seconds is answered `503` with the code [`TEMPORARILY_UNAVAILABLE`](problems.md#temporarily_unavailable) and `Retry-After: 10`.
An export the caller has no right to, or whose fields, filter or sort are wrong, is refused at once, without a turn.

[limits.md](limits.md#for-the-whole-server) lists these numbers with the other limits of the whole server.

When requests run into the limit, add an index to the fields they filter and sort by (`POST /indexes/{collection}`), ask for less with a
filter, or read deep pages by cursor (`after`).

## Deleting many items at once

What Headla keeps of an item (its versions, its draft and its scheduled changes) goes with it, by a trigger on the table of its collection
(see [Revisions](revisions.md#revisions)). The trigger runs once for each statement, not once for each item, so a delete that takes many items
with it stays fast. Measured with SQL in a database with two collections of 100,000 items, each item with one version, one draft and one
scheduled change (200,000 rows in each of the three tables), in a transaction that was rolled back; the middle one of three runs:

| What is deleted | With the triggers | Without them |
|---|---|---|
| 10,000 items in one statement | 167 ms | 10 ms |
| 10,000 items, and with them 10,000 items of another collection (`on_delete: CASCADE`) | 406 ms | 88 ms |
| 10,000 items in 10,000 statements of one transaction (one run) | 2,966 ms | not measured |

The machine was a server with 32 virtual cores and 64 GB, PostgreSQL 16.16 with 128 MB of `shared_buffers`, which did not wait for the disk
(`fsync = off`) and was busy with other builds (a load of about 50), so an idle one should be faster and one that waits for its disk
slower at the commit.

## Size

By 5 December 2026 the binary, the admin WebAssembly and the admin CSS had grown over their budgets. What made them big, and what was done:

- **CSS.** The stylesheet is joined from the files of `admin/styles`, and half of what it shipped was their comments. The joiner now
  leaves comments and blank lines out (text in quotes is kept). No font or image is written into it, and no large block of rules is
  repeated; the rest is the stylesheet of the screens added since the budget was set (data table, filters, permissions, date and
  colour inputs, the phone layout). Its budget went from 20 KB to 30 KB for that reason, and to 40 KB
  for version 0.1: on 29 December 2026 it was 37.6 KB, because the admin had more screens by then.
- **WebAssembly.** The admin was built with the release profile, which is built for speed and keeps the names of every function.
  It now has a profile of its own, `admin-wasm` in `Cargo.toml`: optimised for size (`opt-level = "z"`), link-time optimisation, one
  code-generation unit, stripped. An incremental rebuild after a change in `admin/` takes as long as before (56 s on a server)
  and less processor time.
- **Binary.** The symbol table of the release binary was a fifth of it; the release profile now strips it (`strip = "symbols"`).
  A panic still says its message, file and line; only a backtrace loses the names of the functions. The binary also carries the
  admin, so the smaller WebAssembly made it smaller as well.
- **Exact JSON numbers.** Reading a JSON number as the nearest binary one (`float_roundtrip` of `serde_json`) added 10.7 KB to the admin
  WebAssembly with `gzip` (2,123.4 to 2,134.1 KB) and 0.18 MB to the binary (41.56 to 41.74 MB) on 31 December 2026. The time to read a
  large body stayed within the noise of the machine (medians of 41 runs): 20,000 items (2.2 MB) took 27 ms before and 23 ms after, 600,000
  short decimals (5.6 MB) 36 and 35 ms, and 300,000 numbers of up to 17 digits (5.2 MB), the slowest of the three for this change, 20.0 and 21.2 ms.

`bench/run.sh` on a server (Linux, AMD EPYC, 32 cores, 66 GB, 13 December 2026), release build, 100,000 posts, 8 clients,
5 seconds a scenario. Other programs ran on the machine at the same time; a first run had the p95 of `update` at 28 ms (p99 176 ms) and the
run below 15 ms, so read the write numbers with that in mind.

| Number | 5 December | 13 December | Budget |
|---|---|---|---|
| Server binary (admin included) | 51.2 MB | 35.4 MB | 45 MB |
| Admin WebAssembly, gzip | 2,526 KB | 1,518 KB | 2,000 KB |
| Admin CSS, gzip | 38.3 KB | 28.5 KB | 40 KB |
| Admin JavaScript, gzip | | 14.0 KB | |
| Admin download in all, gzip | 2,580 KB | 1,562 KB | 2,400 KB |
| Start-up until the first answer | | 0.56 s | 2 s |
| Memory at rest (RSS) | | 46.3 MB | 60 MB |
| Memory at the peak of the load (RSS) | | 51.5 MB | 70 MB |
| Admin first contentful paint (cold) | | 41 ms | 150 ms |
| Admin sign-in form ready (cold) | | 178 ms | |

| Scenario | p50 | p95 | p99 | Requests a second | p95 budget |
|---|---|---|---|---|---|
| read one item | 2.16 ms | 2.98 ms | 3.33 ms | 3,547 | 5 ms |
| deep read, two relation levels | 2.66 ms | 3.61 ms | 4.19 ms | 2,904 | 12 ms |
| create | 10.1 ms | 15.0 ms | 16.9 ms | 774 | 18 ms |
| update | 9.67 ms | 15.3 ms | 120 ms | 644 | 18 ms |
| list, filter and sort, no index (`list_scan`) | 71.0 ms | 173 ms | 217 ms | 87.4 | 1,200 ms |
| list, filter and sort, with the index (`list`) | 1.88 ms | 6.02 ms | 9.40 ms | 3,357 | 12 ms |
| search | 44.4 ms | 96.8 ms | 120 ms | 140 | 200 ms |

## ID types

What the key of a collection costs, measured by the suite on Linux (5 December 2026), 100,000 rows each:

| ID type | Insert 100,000 rows | Primary key index |
|---|---|---|
| Random UUID (v4) | 446 ms | 4.05 MB |
| Time-ordered UUID (v7) | 384 ms | 3.03 MB |

A random key lands anywhere in the index, so its pages split and stay about two thirds full; a time-ordered key goes at the end, so the
index is about a quarter smaller and the inserts are faster. The difference grows with the table: once the index no longer fits in memory,
every random insert touches a page that may have to be read from disk. That is why the system tables (sessions, the outbox, jobs) use v7,
while content uses v4 by default: a v7 key shows when the item was made (see [the data model](data-model.md#id-types)). The activity log
and the security events keep their `bigserial` id: the number is the order of the log and the offset its export resumes
from, which a v7 key cannot keep inside one millisecond (see [Tables that keep a counter](data-model.md#tables-that-keep-a-counter)). An earlier run on the
same machine, with the inserts made before the load, gave 1,330 ms and 732 ms: the times vary with what else the machine does, the index
sizes do not.

## Budgets

`bench/budgets.json` holds a ceiling for each number that matters: binary size, start-up, memory at rest and at the peak, the p95 of every
scenario, the size of the admin and its first paint. Every number is lower-is-better, so throughput is reported and not budgeted. A run
that is more than 10 % over a budget fails; between the budget and that margin it passes and says how far over it is. A budget for a
number the suite does not measure fails too, so a budget can not quietly stop meaning anything. Lower a budget when the product gets
faster; raise one only with a reason in the pull request.

## Build speed (for contributors)

Most of the time of a change goes to compiling and linking in the dev profile. Debug info was the largest part of what each build wrote, so
`Cargo.toml` keeps only what a backtrace needs:

```toml
[profile.dev]
opt-level = 1
debug = "line-tables-only"      # file and line numbers in a backtrace, no variables or types
split-debuginfo = "unpacked"    # the debug info stays next to the object files, not bundled at each link

[profile.dev.package."*"]
opt-level = 2
debug = false                   # dependencies: none
```

The tests use the dev profile (there is no separate test profile), and nothing in the release profile changes. A panic in a test still names the
file and line. A debugger that needs the variables of your own crate can be given them for one run:
`CARGO_PROFILE_DEV_DEBUG=2 cargo test -p <crate>`.

Measured on the same machine (an Apple M5 laptop, 10 cores, 16 GB, macOS, `nice -n 19`, `CARGO_BUILD_JOBS=3`), one run each, a clean
target directory before the cold run (`cargo clean`), then a new public function in `crates/api/src/lib.rs` and one in `admin/src/lib.rs`, each
followed by `cargo build --workspace`, then `cargo test --workspace --no-run`; wall seconds, CPU seconds of all child processes and the size of the
target directory were recorded after each step. The machine slows when it is hot, so read the CPU seconds more than the wall seconds; the incremental
rebuild of `crates/api` takes 2 to 3 seconds and one run each cannot tell them apart.

| What | Before | After | Change |
|---|---|---|---|
| `cargo build --workspace`, cold: wall | 432 s | 390 s | -10 % |
| `cargo build --workspace`, cold: CPU | 1,154 s | 1,104 s | -4 % |
| `cargo build --workspace`, cold: target directory | 7.88 GB | 4.66 GB | -41 % |
| incremental rebuild after a function in `crates/api`: wall (CPU) | 2 s (4 s) | 3 s (4 s) | no change |
| incremental rebuild after a function in `admin/`: wall (CPU) | 42 s (115 s) | 34 s (92 s) | -19 % (-20 %) |
| `cargo test --workspace --no-run`, after the build: wall | 434 s | 370 s | -15 % |
| `cargo test --workspace --no-run`, after the build: CPU | 1,331 s | 1,128 s | -15 % |
| target directory after the build and `test --no-run` | 23.55 GB | 14.1 GB | -40 % |

The target directory also holds the nested build of the admin for WebAssembly (`admin-wasm`, built with the profile of the same name). The
directory still grows with every incremental build (about 0.1 to 0.5 GB each), and `cargo clean` removes it.

## Repeat it

Say what you ran on: the report (`bench.json`) holds the machine (operating system, processor, cores, memory), the size of the data, the number of
clients, the seconds a scenario and whether the server was a release build (a debug build is measured but the report says its numbers are
not comparable). Run it on an idle machine, one run at a time, with the same PostgreSQL and Redis as the numbers you compare with.
