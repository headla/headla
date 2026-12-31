#!/bin/sh
# The merge gate's proof that the tests catch faults (issue #521), after the other checks of a merge pass:
# mutation testing of the functions the change touched, and the baselines that may only shrink (issue #629).
# usage: .github/scripts/merge-gate.sh [--base REF]   (base: HEADLA_GATE_BASE or origin/main)
# The figures go to shots/merge-gate/report.md for the pull request text; the last line says
# MERGE_GATE_OK or MERGE_GATE_FAILED, and the exit code is 0 only for MERGE_GATE_OK.
set -eu
cd "$(dirname "$0")/../.."
# The report of an earlier run (maybe of another branch) goes first: when a step below fails, no old figures
# remain for a merge script to put into the pull request text.
rm -rf shots/merge-gate
sh .github/scripts/gate-tools.sh
exec python3 -I .github/scripts/merge_gate.py all "$@"
