#!/usr/bin/env python3
"""Line coverage per crate from `cargo llvm-cov --json --summary-only`.

Writes a Markdown table to $GITHUB_STEP_SUMMARY (or stdout) and exits 1 when a
gated crate is below the target.

usage: coverage.py cov.json [target-percent] [gated crates...]
"""
import collections
import json
import os
import sys

path = sys.argv[1]
target = float(sys.argv[2]) if len(sys.argv) > 2 else 80.0
gated = sys.argv[3:] or ["core", "db", "access"]

data = json.load(open(path, encoding="utf-8"))
lines = collections.defaultdict(lambda: [0, 0])
for f in data["data"][0]["files"]:
    name = f["filename"].replace("\\", "/")
    if "/crates/" not in name:
        continue
    crate = name.split("/crates/")[1].split("/")[0]
    summary = f["summary"]["lines"]
    lines[crate][0] += summary["covered"]
    lines[crate][1] += summary["count"]

rows = ["| Crate | Lines covered | Coverage | Target |", "|---|---:|---:|---|"]
failed = []
for crate, (covered, count) in sorted(lines.items()):
    pct = 100.0 * covered / count if count else 100.0
    gate = f"{target:.0f}%" if crate in gated else "-"
    mark = ""
    if crate in gated and pct < target:
        failed.append(f"headla-{crate} {pct:.1f}%")
        mark = " (below target)"
    rows.append(f"| headla-{crate} | {covered}/{count} | {pct:.1f}%{mark} | {gate} |")

report = "## Coverage\n\n" + "\n".join(rows) + "\n"
out = os.environ.get("GITHUB_STEP_SUMMARY")
if out:
    with open(out, "a", encoding="utf-8") as f:
        f.write(report)
print(report)
if failed:
    print("Coverage below target: " + ", ".join(failed), file=sys.stderr)
    sys.exit(1)
