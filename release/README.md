# The last release

What the build compares every change with (issue #241). Do not edit these files by hand: `sh .github/scripts/release-baseline.sh`
makes them when a release is cut, and
`sh .github/scripts/release-baseline.sh --fixture-only` remakes only `fixture.sql` when a migration changed before it was released. [docs/upgrades.md](../docs/upgrades.md) says what each is for.

- `version.txt`: the version of the last release.
- `openapi.json`: its OpenAPI document.
- `answers.json`: the shape of what its API answered.
- `fixture.sql`: its project (a PostgreSQL dump).
- `breaking.txt`: the breaking changes a major version lets through.
- `THIRD-PARTY-LICENSES.html`: the licence of every Rust crate and bundled file it ships, shipped with the release
  ([docs/licences.md](../docs/licences.md)).
