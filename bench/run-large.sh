#!/bin/sh
# The large suite (issue #525) in one command: the server and the data model of bench/run.sh with two million posts, then the first
# page of a filtered and sorted list, the exact and the estimated count, a deep page by cursor (and by page number, for comparison),
# the admin's content list and an export of 100,000 rows as CSV, against bench/large-budgets.json.
#
#   bench/run-large.sh [report.json]
#
# It needs PostgreSQL (DATABASE_URL) with about 3 GB free, and takes about ten minutes after the build. It runs the way bench/run.sh
# runs (`nice -n 19`, one run at a time, HEADLA_BENCH_GUARD) and exits 1 when a number is more than 10 % over its budget.
# HEADLA_BENCH_ITEMS (2000000), HEADLA_BENCH_CONCURRENCY (8) and HEADLA_BENCH_SECONDS (5) change the run.
set -eu
cd "$(dirname "$0")/.."
HEADLA_BENCH_SUITE=large exec sh bench/run.sh "${1:-bench-large.json}"
