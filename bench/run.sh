#!/bin/sh
# The benchmark suite in one command: builds the release server and the runner, runs the suite one at a time, and prints the table.
#
#   bench/run.sh [report.json]
#
# It needs PostgreSQL (DATABASE_URL, default postgres://postgres@localhost:5432/headla) and, for the first-paint number, a headless
# Chromium (HEADLA_CHROMIUM); without Chromium that one number is left out and said so. A run takes a few minutes after the build and
# uses about a gigabyte of memory for the data. It exits 1 when a number is more than 10 % over its budget in bench/budgets.json.
#
# Keep the machine usable (the same rules as every heavy job): everything runs under `nice -n 19`, only one run at a time (a lock
# folder, HEADLA_BENCH_LOCK to move it), and HEADLA_BENCH_GUARD can name a command that starts the job under a heat and memory
# guard (it is put in front of the build and of the run). Settings: HEADLA_BENCH_ITEMS (100000), HEADLA_BENCH_CONCURRENCY (8 clients),
# HEADLA_BENCH_SECONDS (5 for each scenario), HEADLA_BENCH_BIN (a server binary to measure instead of the release build).
set -eu
cd "$(dirname "$0")/.."

lock="${HEADLA_BENCH_LOCK:-${TMPDIR:-/tmp}/headla-bench.lock}"
if ! mkdir "$lock" 2>/dev/null; then
  echo "Another benchmark is running (or died: remove $lock)." >&2
  exit 3
fi
trap 'rmdir "$lock"' EXIT INT TERM

guard="${HEADLA_BENCH_GUARD:-}"
target="${CARGO_TARGET_DIR:-target}"
report="${1:-bench.json}"

# shellcheck disable=SC2086
$guard nice -n 19 cargo build --release --locked -p headla -p headla-check
# shellcheck disable=SC2086
$guard nice -n 19 "$target/release/headla-check" --bench "$report"
