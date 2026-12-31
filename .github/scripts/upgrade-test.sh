#!/bin/sh
# The upgrade test of issue #241, in two parts. Both run on the project of the last release (release/fixture.sql: the demo and a
# collection for every field type and every kind of relation), after this build's migrations ran on it.
#
#   1. cargo test -p headla --test upgrade: nothing is lost (tables, columns, rows) and every field of the answers of the last
#      release is still there (release/answers.json).
#   2. The full self-test on the same project: HEADLA_CHECK_RESTORE loads the fixture into the schema of the run before the server
#      starts, and every step then works on the upgraded project.
#
# Usage: sh .github/scripts/upgrade-test.sh [report.json]   (PostgreSQL and a headless Chromium: HEADLA_CHROMIUM, as for the self-test)
set -e
cd "$(dirname "$0")/../.."
report="${1:-upgrade-self-test.json}"
cargo test -p headla --test upgrade --locked
HEADLA_CHECK_RESTORE="$PWD/release/fixture.sql" cargo run -p headla-check --locked -- --full-self-test "$report"
echo "upgrade test: passed (report: $report)"
