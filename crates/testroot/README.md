# headla-testroot

Small helpers for tests that read files of their repository. It uses only the Rust standard library and no other
Headla crate, so it can later be published by itself (see "Standalone crates" in `ARCHITECTURE.md`).

## What it does

- `manifest_dir(env!("CARGO_MANIFEST_DIR"))` gives the folder of the crate under test. The value Cargo sets when the
  test runs wins; the folder the test was built in is only the fallback. Two checkouts that share one target folder
  build a test to the same file, so a test that used the built value could read the other checkout's files.
- `recorded::compare` and `recorded::assert_same` hold a test's output to a copy recorded next to the test, and name
  the first line that differs. `recorded::bless` writes the copy anew when a change is meant.
- `watchdog::finishes_within` runs work on its own thread and ends the test run with a failure when the work does
  not finish in time, so code that loops forever shows as a failed test, not as a run that timed out.
- `cluster::Cluster` starts a PostgreSQL server of the test's own on a free port and removes it when dropped, for what a
  shared server cannot show (its roles and settings). It needs PostgreSQL's programs: `HEADLA_PG_BIN`, or the newest
  version in `/usr/lib/postgresql`, or Postgres.app. Without them the test says so and passes.
- `again::passes_again` runs a test a second time in a process of its own that a shell prepared (`umask 000`,
  `ulimit -f 8`), for what belongs to a whole process. Unix only.

## Use

```rust,ignore
let folder = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"));
let now = std::fs::read_to_string(folder.join("tests/output.txt")).unwrap_or_default();
headla_testroot::recorded::assert_same(&folder.join("tests/output.golden"), &now, 1);
```

## Example

`examples/recorded_output.rs` uses `manifest_dir`, `recorded` and `watchdog` outside a test:

```sh
cargo run -p headla-testroot --example recorded_output
```

## Tests

`cargo test -p headla-testroot` runs the unit tests in each module.
