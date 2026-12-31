#!/bin/sh
# Installs the tool of the merge gate (.github/scripts/merge-gate.sh) at its exact pinned version, and does
# nothing when that version is already installed. check-pins.sh checks that it stays pinned and that CI installs
# the same version.
set -eu
CARGO_MUTANTS_VERSION="=27.1.0"

if ! cargo mutants --version 2>/dev/null | grep -q " ${CARGO_MUTANTS_VERSION#=}\$"; then
  nice -n 5 cargo install cargo-mutants --version "$CARGO_MUTANTS_VERSION" --locked --quiet
fi
echo "merge gate tool: cargo-mutants ${CARGO_MUTANTS_VERSION#=}"
