"""Put the rulesets of `.github/rulesets/` on the live GitHub repository (issue #775).

The required checks of `main.json` are the job names of `.github/workflows/ci.yml` (crates/arch/tests/rulesets.rs).
When a change renames a job, the live ruleset still asks for the old name until it is updated, and every pull
request then waits for a check that never reports. So the step that merges a change to `.github/rulesets/` runs this
script right after the merge.

Each file updates the live repository ruleset of the same `name` (PUT), or creates it when none has that name
(POST). It runs `gh api` with the `{owner}/{repo}` placeholders, so it acts on the repository of the current clone
(or of `GH_REPO`). A refused call stops the script with gh's message and a non-zero exit; the listing comes first,
so a refused listing changes nothing.

Usage: python3 .github/scripts/apply_rulesets.py
"""
import json
import subprocess
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parents[1] / "rulesets"
RULESETS = "repos/{owner}/{repo}/rulesets"


def gh(*args):
    """gh's stdout; a failed call stops the script with gh's message."""
    try:
        out = subprocess.run(["gh", *args], capture_output=True, text=True, errors="replace")
    except OSError as e:
        sys.exit(f"gh is needed to apply the rulesets: {e}")
    if out.returncode != 0:
        sys.exit(f"gh {' '.join(args)} failed: {(out.stderr or out.stdout).strip()}")
    return out.stdout


def live():
    """{name: id} of the rulesets the repository itself holds."""
    listed = json.loads(gh("api", f"{RULESETS}?includes_parents=false") or "[]")
    return {r["name"]: r["id"] for r in listed}


def name_of(path):
    try:
        return json.loads(path.read_text())["name"]
    except (OSError, ValueError, KeyError, TypeError) as e:
        sys.exit(f"{path} is not a ruleset with a name: {e}")


def main():
    ids = live()
    for path in sorted(FOLDER.glob("*.json")):
        name = name_of(path)
        if name in ids:
            gh("api", "--method", "PUT", f"{RULESETS}/{ids[name]}", "--input", str(path))
            print(f"updated {name} (id {ids[name]}) from {path.name}")
        else:
            gh("api", "--method", "POST", RULESETS, "--input", str(path))
            print(f"created {name} from {path.name}")


if __name__ == "__main__":
    main()
