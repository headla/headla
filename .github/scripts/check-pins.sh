#!/bin/sh
# Fails if any external dependency in a Cargo.toml is not pinned to one exact
# version ("=x.y.z"), if a GitHub Action is not pinned to a commit SHA, or if a
# CI container image, a base image of deploy/Dockerfile, the release's BuildKit image or its SBOM
# scanner has no digest. Run it locally before a pull request.
set -eu
cd "$(dirname "$0")/../.."
bad=0

for f in $(git ls-files '*Cargo.toml'); do
  out=$(awk '
    /^\[/ { deps = ($0 ~ /dependencies\]/) ; next }
    deps && /=/ && !/^[[:space:]]*#/ && !/path[[:space:]]*=/ && !/workspace[[:space:]]*=[[:space:]]*true/ && !/"=[0-9]/ { print }
  ' "$f")
  if [ -n "$out" ]; then
    echo "Not pinned to an exact version in $f:"; echo "$out" | sed 's/^/  /'; bad=1
  fi
done

out=$(grep -nE '^\s*-?\s*uses:' .github/workflows/*.yml | grep -vE '@[0-9a-f]{40}' || true)
if [ -n "$out" ]; then echo "Actions not pinned to a commit SHA:"; echo "$out" | sed 's/^/  /'; bad=1; fi

out=$(grep -nE '^\s*image:' .github/workflows/*.yml | grep -v '@sha256:' || true)
if [ -n "$out" ]; then echo "Container images without a digest:"; echo "$out" | sed 's/^/  /'; bad=1; fi

# The merge gate's tool: one exact version in gate-tools.sh, and CI installs the same one.
v=$(sed -n 's/^CARGO_MUTANTS_VERSION="=\([0-9][0-9.]*\)"$/\1/p' .github/scripts/gate-tools.sh 2>/dev/null || true)
if [ -z "$v" ]; then
  echo "cargo-mutants is not pinned to an exact version in .github/scripts/gate-tools.sh"; bad=1
else
  install="tool: cargo-mutants@$v"
  out=$(grep -nF "tool: cargo-mutants" .github/workflows/*.yml | grep -vF "$install" || true)
  # grep -F above has no anchors: also refuse a longer version that starts with this one (27.1.0x).
  exact=$(printf '%s' "$install" | sed 's/\./\\./g')
  out2=$(grep -nF "$install" .github/workflows/*.yml | grep -vE "${exact}[[:space:]]*\$" || true)
  out=$(printf '%s\n%s' "$out" "$out2" | sed '/^$/d')
  if [ -n "$out" ]; then echo "CI installs cargo-mutants at another version than gate-tools.sh ($v):"; echo "$out" | sed 's/^/  /'; bad=1; fi
  # Each CI job that runs the gate or the tests of the workspace (they hold the gate's tests) installs the
  # tool, so no job builds it from source; and some job runs the gate.
  out=$(awk -v want="$install" '
    function done_job() {
      if (job != "" && needs && !has) printf "the CI job %s runs the merge gate or its tests without `%s`\n", job, want
    }
    FNR == 1 { done_job(); in_jobs = 0; job = "" }
    /^jobs:/ { in_jobs = 1; next }
    in_jobs && /^  [A-Za-z0-9_-]+:[[:space:]]*$/ { done_job(); job = $1; sub(/:$/, "", job); needs = 0; has = 0; next }
    in_jobs && /^[^[:space:]#]/ { done_job(); in_jobs = 0; job = "" }
    job != "" {
      line = $0; sub(/^[[:space:]]*/, "", line); sub(/[[:space:]]*$/, "", line)
      if (line == want) has = 1
      if (index($0, "merge-gate.sh")) { needs = 1; gate = 1 }
      if (index($0, "-p headla-arch")) needs = 1
      if ((index($0, "cargo test") || index($0, "cargo llvm-cov")) && index($0, "--workspace")) needs = 1
    }
    END { done_job(); if (!gate) print "no CI job runs the merge gate (.github/scripts/merge-gate.sh)" }
  ' .github/workflows/*.yml)
  if [ -n "$out" ]; then echo "$out"; bad=1; fi
fi

# The tool of the third-party licence list: one exact version in third-party-licenses.sh, and CI installs that one.
# (crates/arch/tests/third_party.rs makes sure the script is there and that CI and the release run it.)
if [ -f .github/scripts/third-party-licenses.sh ]; then
  a=$(sed -n 's/^CARGO_ABOUT_VERSION="=\([0-9][0-9.]*\)"$/\1/p' .github/scripts/third-party-licenses.sh)
  if [ -z "$a" ]; then
    echo "cargo-about is not pinned to an exact version in .github/scripts/third-party-licenses.sh"; bad=1
  else
    out=$(grep -HnoE 'cargo-about(@[0-9A-Za-z.+-]*)?' .github/workflows/*.yml | awk -F: -v want="cargo-about@$a" '$3 != want' || true)
    if [ -n "$out" ]; then echo "CI installs cargo-about at another version than third-party-licenses.sh ($a):"; echo "$out" | sed 's/^/  /'; bad=1; fi
    if ! grep -qF "cargo-about@$a" .github/workflows/*.yml; then echo "no CI job installs cargo-about@$a"; bad=1; fi
  fi
fi

# The test browser of the self-test (issue #2050): one exact version and the SHA-256 of its package in test-browser.sh.
if [ -f .github/scripts/test-browser.sh ]; then
  if ! grep -qE '^version=[0-9]+(\.[0-9]+){3}$' .github/scripts/test-browser.sh ||
     ! grep -qE '^sum=[0-9a-f]{64}$' .github/scripts/test-browser.sh; then
    echo "The test browser has no exact version or no SHA-256 in .github/scripts/test-browser.sh"; bad=1
  fi
fi
# The scanner of the attack scan (issue #501): one exact version and the SHA-256 of its package in zap-tools.sh.
# (crates/arch/tests/release_baseline.rs makes sure that a release runs the scan.)
if [ -f .github/scripts/zap-tools.sh ]; then
  if ! grep -qE '^ZAP_VERSION="=[0-9]+\.[0-9]+\.[0-9]+"$' .github/scripts/zap-tools.sh; then
    echo "ZAP is not pinned to an exact version in .github/scripts/zap-tools.sh"; bad=1
  fi
  if ! grep -qE '^ZAP_SHA256="[0-9a-f]{64}"$' .github/scripts/zap-tools.sh; then
    echo "ZAP's package has no SHA-256 in .github/scripts/zap-tools.sh"; bad=1
  fi
fi

# The release image (issue #7): its base, the BuildKit image that builds it and the scanner that makes its SBOM
# (`--attest ...,generator=`), each a tag plus digest. `--sbom=true` names no scanner, so BuildKit would pull its default by tag.
out=$( (grep -nE '^FROM ' deploy/Dockerfile 2>/dev/null; grep -nE 'driver-opt image=' .github/workflows/*.yml
  grep -noE 'generator=[^[:space:],]+' .github/workflows/*.yml | sed 's/$/ (SBOM scanner)/') | grep -v '@sha256:' || true)
sbom=$(grep -nE -- '--sbom(=|[[:space:]]|$)' .github/workflows/*.yml | sed 's/$/ (names no SBOM scanner)/' || true)
[ -z "$sbom" ] || out=$(printf '%s\n%s' "$out" "$sbom" | sed '/^$/d')
if [ -n "$out" ]; then echo "Release images without a digest:"; echo "$out" | sed 's/^/  /'; bad=1; fi

[ -f rust-toolchain.toml ] || { echo "rust-toolchain.toml is missing"; bad=1; }

if [ "$bad" -eq 0 ]; then echo "All versions are pinned."; fi
exit "$bad"
