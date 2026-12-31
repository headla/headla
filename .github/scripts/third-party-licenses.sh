#!/bin/sh
# Writes THIRD-PARTY-LICENSES.html (issue #9): the full licence of every Rust crate a release ships, made by
# cargo-about from its configuration .github/licences/about.toml and the template .github/licences/about.hbs,
# followed by the licence files that NOTICE names for the files Headla bundles (fonts, icons, the self-test's vendored
# script, the password lists). It fails when a crate has a licence about.toml does not accept or a licence text
# cargo-about cannot find, so nothing ships unlisted.
# release-baseline.sh runs it when a release is cut; CI runs it on every pull request; release.yml writes it again
# for a tagged release and attaches it to the release. check-pins.sh checks that
# cargo-about stays pinned and that CI installs the same version.
#
#   sh .github/scripts/third-party-licenses.sh [output file]   (default: release/THIRD-PARTY-LICENSES.html)
set -eu
cd "$(dirname "$0")/../.."
CARGO_ABOUT_VERSION="=0.9.3"
out=${1:-release/THIRD-PARTY-LICENSES.html}

if ! cargo about --version 2>/dev/null | grep -q " ${CARGO_ABOUT_VERSION#=}\$"; then
  nice -n 5 cargo install cargo-about --version "$CARGO_ABOUT_VERSION" --features cli --locked --quiet
fi

crates="$out.crates"
trap 'rm -f "$crates"' EXIT
# cargo-about reads only Cargo.lock and the crate sources: the crates are fetched first, then it runs offline, so it
# takes no licence text from the network and writing the list again from a tagged commit gives the same file.
cargo fetch --locked --quiet
cargo about generate --offline --locked --fail --config .github/licences/about.toml --output-file "$crates" .github/licences/about.hbs
# The licence files NOTICE names go where about.hbs marks; crates/arch/tests/third_party.rs makes sure NOTICE names
# one for every folder of bundled files.
sh .github/scripts/bundled-licences.sh "$crates" "$out"
echo "third-party licences written to $out"
