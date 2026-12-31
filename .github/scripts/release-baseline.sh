#!/bin/sh
# Make the baseline of a release (issue #241). Run it on the commit that is tagged, with PostgreSQL running and `pg_dump` on the PATH
# (or PG_DUMP set), and commit the result with the tag. From then on every change is compared with this release:
#
#   release/version.txt   the version of the release (the workspace version)
#   release/openapi.json  the OpenAPI document (a copy of crates/api/tests/openapi.golden.json)
#   release/answers.json  the shape of the answers of the API on the project of the release
#   release/fixture.sql   the project of the release: the demo and a collection for every field type and every kind of relation
#   release/breaking.txt  the breaking changes a major version lets through: emptied, they are part of the release now
#   release/THIRD-PARTY-LICENSES.html  the licence of every Rust crate and bundled file the release ships (issue #9)
#
# `--fixture-only` (issue #972) remakes only release/fixture.sql, for a migration that changed before it was released:
# the fixture then records the new migration, and the API reference (openapi.json, answers.json) stays that of the last release.
# Otherwise, before it writes anything it runs both benchmark suites (issue #525): a number more than 10 % over its budget
# (bench/budgets.json, bench/large-budgets.json) stops the release. They need PostgreSQL, Redis and the headless Chromium of HEADLA_CHROMIUM.
# Then it runs the attack scan (issue #501, attack-scan.sh, which needs Java): a finding of Medium or High risk without a rule stops it too.
# Any other argument is refused before anything runs, so a mistyped `--fixture-only` never overwrites the API reference (issue #1014).
set -e
if [ "$#" -gt 1 ] || { [ "$#" -eq 1 ] && [ "$1" != "--fixture-only" ]; }; then
  echo "release-baseline.sh: unknown arguments: $*" >&2
  echo "usage: sh .github/scripts/release-baseline.sh [--fixture-only]" >&2
  exit 2
fi
cd "$(dirname "$0")/../.."
if [ "$1" = "--fixture-only" ]; then
  cargo test -p headla --test upgrade --locked -- --ignored --exact bless_the_release_fixture
  echo "release/fixture.sql remade; the other files of release/ are unchanged"
  exit 0
fi
sh bench/run.sh "${CARGO_TARGET_DIR:-target}/release-bench.json"
sh bench/run-large.sh "${CARGO_TARGET_DIR:-target}/release-bench-large.json"
sh .github/scripts/attack-scan.sh
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
cargo test -p headla-api --test openapi_golden --locked
cp crates/api/tests/openapi.golden.json release/openapi.json
printf '%s\n' "$version" > release/version.txt
cargo test -p headla --test upgrade --locked -- --ignored bless_the_release_baseline
sh .github/scripts/third-party-licenses.sh release/THIRD-PARTY-LICENSES.html
grep -v '^[^#]' release/breaking.txt > release/breaking.tmp && mv release/breaking.tmp release/breaking.txt
echo "release baseline for $version written to release/"
