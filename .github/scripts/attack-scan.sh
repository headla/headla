#!/bin/sh
# The attack scan of a running server (issue #501), required before each release: OWASP ZAP's baseline scan (the spider and the
# passive rules) and its API scan (every route of the OpenAPI document, with the active rules), each signed in as the demo
# administrator and as the demo author.
#
#   sh .github/scripts/attack-scan.sh [report folder]      (default: attack-scan/ in the target directory)
#
# It attacks only the server it starts itself: a release build on a free port of 127.0.0.1, with a database of its own
# (`<name of the database of DATABASE_URL>_attack_scan`, dropped and made again for each person). The server and ZAP are stopped at
# the end, also after a failure. It needs PostgreSQL, Redis and Java, and takes about an hour; docs/releases.md says how to read
# the result. Settings: HEADLA_ZAP_DIR (where ZAP is kept), HEADLA_SCAN_BIN (a server binary to scan instead of the release build).
#
# It exits 1 for a finding of Medium or High risk that .github/attack-scan-rules.txt does not list, for an answer with status 500, and
# for a scan that did not run to its end.
set -eu
cd "$(dirname "$0")/../.."
target="${CARGO_TARGET_DIR:-target}"
zap=$(sh .github/scripts/zap-tools.sh)
binary="${HEADLA_SCAN_BIN:-}"
if [ -z "$binary" ]; then
  nice -n 19 cargo build --release --locked -p headla
  binary="$target/release/headla"
fi
exec nice -n 19 python3 -I .github/scripts/attack_scan.py run "$zap" "$binary" "${1:-$target/attack-scan}"
