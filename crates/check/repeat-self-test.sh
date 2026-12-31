#!/bin/sh
# Run the full self-test N times in a row and report how many runs passed (issue #107: a test
# that fails one run in five hides real failures, so "20 in a row" is the bar).
#
#   crates/check/repeat-self-test.sh [N] [FOLDER]
#
# N defaults to 20. Each run writes FOLDER/run-<i>.json (the report, with the time of every step)
# and FOLDER/run-<i>.log; FOLDER defaults to a new folder under $TMPDIR. The script builds
# `headla-check` once (set HEADLA_CHECK_BIN to use a binary you built) and needs PostgreSQL, Redis
# and a headless Chromium as the self-test does (see CONTRIBUTING.md). It prints one line per run,
# the failing steps of a run that failed and, at the end, "passed X of N". The exit code is 0 only
# when every run passed. Run it under `nice -n 19` on a laptop: it takes about N minutes.
#
# A menu of the admin that needed a second press (the self-test presses again when the list did not
# come or went again, issue #556) is named under its run, with what the page did, and counted at the
# end: "menus pressed again: X". The test menu of the menu-reopen step closes on purpose and is not
# counted. A count above 0 is a menu the admin closed by itself: find out why.

set -u
N="${1:-20}"
DIR="${2:-${TMPDIR:-/tmp}/headla-repeat-$$}"
case "$N" in
    '' | *[!0-9]* | 0)
        echo "usage: $0 [N] [FOLDER]   (N is a number of runs, at least 1)" >&2
        exit 2
        ;;
esac
mkdir -p "$DIR" || exit 2

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
if [ -n "${HEADLA_CHECK_BIN:-}" ]; then
    BIN="$HEADLA_CHECK_BIN"
else
    (cd "$ROOT" && cargo build -p headla-check --locked) || exit 2
    BIN="${CARGO_TARGET_DIR:-$ROOT/target}/debug/headla-check"
fi
[ -x "$BIN" ] || { echo "no self-test binary at $BIN" >&2; exit 2; }

# One line about a report: how long it took, the failing steps and the slowest ones.
summary() {
    python3 -I - "$1" <<'PY'
import json, sys
try:
    doc = json.load(open(sys.argv[1]))
except Exception as e:
    print(f"    no report: {e}")
    raise SystemExit
steps = doc.get("steps", [])
for s in steps:
    if not s.get("passed"):
        print(f"    FAILED {s['step']} ({s.get('ms', 0)} ms): {s.get('detail', '')[:300]}")
slow = sorted(steps, key=lambda s: -s.get("ms", 0))[:3]
print("    {} s in all; slowest: {}".format(
    round(doc.get("total_ms", 0) / 1000),
    ", ".join(f"{s['step']} {s.get('ms', 0)} ms" for s in slow)))
PY
}

# The lines of a run's log about a real menu that needed a second press.
again_in() {
    grep -F 'the menu opened on press' "$1" 2>/dev/null | grep -vF 't556-button'
}

passed=0
again=0
i=1
while [ "$i" -le "$N" ]; do
    "$BIN" "$DIR/run-$i.json" >"$DIR/run-$i.log" 2>&1
    code=$?
    if [ "$code" -eq 0 ]; then
        passed=$((passed + 1))
        echo "run $i of $N: passed"
    else
        echo "run $i of $N: FAILED (exit $code), see $DIR/run-$i.log"
    fi
    summary "$DIR/run-$i.json"
    lines="$(again_in "$DIR/run-$i.log")"
    if [ -n "$lines" ]; then
        echo "$lines" | sed 's/^/    PRESSED AGAIN /'
        again=$((again + $(echo "$lines" | wc -l)))
    fi
    i=$((i + 1))
done

echo "passed $passed of $N"
echo "menus pressed again: $again"
echo "reports and logs are in $DIR"
[ "$passed" -eq "$N" ]
