# Licences of third-party code

Headla is licensed under FSL-1.1-ALv2 ([LICENSE.md](../LICENSE.md)). Everything it is built with or ships that Headla did not
write keeps its own licence. This page says how that is checked (issue #9).

## What keeps it right

| Check | Where | Fails when |
| --- | --- | --- |
| Licences of the Rust crates | `cargo deny check licenses`, rules in `deny.toml` | a crate uses a licence that is not on the allow list (permissive licences only; MPL-2.0 and CC0-1.0 for one crate each) |
| The release's licence list | `.github/scripts/third-party-licenses.sh` (cargo-about, with its configuration `.github/licences/about.toml` and template `.github/licences/about.hbs`), run by CI and by `release-baseline.sh` | a crate has a licence `about.toml` does not accept, or cargo-about cannot find its licence text; `NOTICE` names a licence file that is missing; `about.hbs` does not hold the line `<!-- bundled-files -->` exactly once (`bundled-licences.sh` puts the bundled files' licences there) |
| The two lists agree | `crates/arch/tests/third_party.rs` | `about.toml` accepts a licence `deny.toml` does not allow, or the other way round, for all crates or for one |
| Bundled files | `crates/arch/tests/third_party.rs` | a font, a file in a `vendor/` folder, or a file in `admin/assets/lucide/` or `crates/core/data/` is not named in `NOTICE` by its path; its folder has no licence file that `NOTICE` names; or `NOTICE` names a path that is gone |
| Pinned tools | `.github/scripts/check-pins.sh` | cargo-about is not pinned to one version in the script, or CI installs another one |

To allow a new licence, change `deny.toml` and `.github/licences/about.toml` in the same pull request. To bundle a new third-party file, put its
licence file beside it and name both in `NOTICE`.

## THIRD-PARTY-LICENSES.html

`sh .github/scripts/third-party-licenses.sh` writes `release/THIRD-PARTY-LICENSES.html`: the full licence text of every Rust
crate Headla is built with (the server and the admin; crates used only by tests are left out, and so are Headla's own crates),
grouped by licence, followed by every licence file that `NOTICE` names for the bundled files. `release-baseline.sh` writes it
when a release is cut, and it is committed with the release's tag. When the tag (`v…`) is pushed, the workflow
`.github/workflows/release.yml` writes the list again from the tagged commit, fails if it differs from the committed one, and
adds it to the release's assets, which `SHA256SUMS` covers. cargo-about runs offline after `cargo fetch --locked`, so the list
depends only on `Cargo.lock` and the crate sources, never on a network service. CI runs on a change to
`NOTICE` too, since both checks read it. The script installs cargo-about 0.9.3 the first time it runs.

## The scan before the first release

ScanCode Toolkit 32.4.1 scanned every file git tracks (2,556 files) on 20 December 2026 for licence and copyright notices
(`scancode -clp`). Every finding was read:

- **Headla's own licence**: `LICENSE.md`, `NOTICE`, `README.md`, `CONTRIBUTING.md` and the workspace manifests name
  FSL-1.1-ALv2 and its Apache-2.0 future licence. The OpenAPI documents name the same licence. Expected.
- **Bundled files**, each with its licence file and named in `NOTICE`: the Inter and Noto fonts (OFL-1.1), the Lucide icons
  (ISC, with Feather's MIT), axe-core in the self-test (MPL-2.0).
- **Fixed by the scan**: axe-core's minified file holds code of other projects (core-js with its own copyright line, and more);
  the scan found that their MIT and ISC notices were not in the repository. They are now in
  `crates/check/vendor/axe-core/LICENSE-3RD-PARTY.txt`, the file axe-core 4.14.1 ships for them. The password lists in
  `crates/core/data/` had their notices only in a README; the MIT licence text of SecLists and the Open Government Licence
  attribution are now in `LICENSE-SecLists.txt` and `LICENSE-OGL.txt` beside them, and `NOTICE` names every list by its path.
- **Mentions, not licensed code**: comments and documents that name a licence while explaining a choice (MPL-2.0 in
  `crates/core/src/items/html.rs` and `docs/accessibility.md`, CDLA-Permissive-2.0 in `docs/connections.md`, CC BY-SA 4.0 in
  `docs/asvs.md`, which gives the ASVS requirements in its own words, GPL in `CONTRIBUTING.md` as an example of what not to
  submit), the licence lists in `deny.toml`, and tests that look for a licence text.
- **Not shipped**: `crates/check/look/review-403/` is the tool that draws the look review's reference pictures. Its
  `package.json` pins five npm packages under MIT; none of them is in the repository or in a release.
- **False copyright findings**: two in `crates/arch/tests/openapi_inputs.rs`, where `(c)` is a closure argument in test text.

No file holds code copied from another project without its notice, and no copyleft licence was found in code that ships.
