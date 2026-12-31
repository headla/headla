#!/usr/bin/env python3
"""Known faults in the libraries of `main` and of the last release (issue #1510); `.github/workflows/advisories.yml` runs it every day
at the root of the repository, and `crates/arch/tests/known_faults.rs` runs it on planted ones. Only the standard library.

    python3 -I .github/scripts/advisories.py check FOUND.json     # run cargo deny on both; write what it found to FOUND.json
    python3 -I .github/scripts/advisories.py report FOUND.json    # open an issue for each fault that never had one (needs `gh`)

`check` exits 1 when there is a fault and 2 when a check could not run or not finish; what was found is written all the same.
"""
import json
import os
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True  # no __pycache__ next to the scripts
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cvss import severity  # noqa: E402
from release import release_key  # noqa: E402


def output(*command):
    """What a command prints; a command that fails ends the script, so nothing is decided on half an answer."""
    return subprocess.run(command, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def last_release():
    """The tag of the highest released version (a pre-release is none); None before the first release."""
    tags = [(release_key(tag[1:]), tag) for tag in output("git", "tag", "--list", "v*").split()]
    return max((t for t in tags if t[0] is not None), default=(None, None))[1]


def deny(folder):
    """The faults cargo deny finds in the lock file of `folder`, {key: fault}, and whether it finished: an error that is no fault means that
    a part of the check did not happen, so its output is printed. Both folders are judged by the deny.toml of this checkout, so an
    exception that is decided after a release holds for that release too."""
    command = ["cargo", "deny", "--locked", "--manifest-path", os.path.join(folder, "Cargo.toml"), "--format", "json",
               "--config", "deny.toml", "check", "advisories"]
    run = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
    faults, finished = {}, True
    for line in run.stdout.splitlines():
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        kind, fields = entry.get("type"), entry.get("fields", {})
        if kind == "log" and fields.get("level") == "ERROR":
            finished = False
        elif kind == "diagnostic" and fields.get("code") == "index-failure":
            finished = False  # only a warning, but the crate was not checked for a withdrawn version
        elif kind == "diagnostic" and fields.get("severity") == "error":
            finished = add_fault(faults, fields) and finished
    # cargo deny exits 1 for a fault; any other code, or 1 without a fault, is a run that broke off.
    finished = finished and run.returncode == (1 if faults else 0)
    if not finished:
        print(run.stdout, file=sys.stderr)
    return faults, finished


def add_fault(faults, fields):
    """Adds an error of cargo deny under its advisory, or under the crate and version when the version was withdrawn; False when the
    error is neither."""
    crates = sorted({"%s %s" % (g["Krate"]["name"], g["Krate"]["version"]) for g in fields.get("graphs", []) if "Krate" in g})
    advisory = fields.get("advisory")
    if advisory:
        key, title = advisory["id"], "A known fault in the library %s: %s" % (advisory["package"], advisory["id"])
        text, cvss = advisory["title"], advisory.get("cvss")
    elif fields.get("code") == "yanked" and crates:
        key, title = crates[0], "A withdrawn version of a library: %s" % crates[0]
        text, cvss = "The authors of the library withdrew this version.", None
    else:
        return False
    fault = faults.setdefault(key, {"title": title, "text": " ".join(text.split()), "cvss": cvss, "crates": [], "where": []})
    fault["crates"] = sorted(set(fault["crates"]) | set(crates))
    return True


def outcome(faults, finished):
    """What the log says of one folder."""
    names = ", ".join(faults)
    if finished:
        return names or "no known fault"
    return "the check could not finish" + ("; found: " + names if names else "")


def check(path):
    found, failed = {}, False
    with tempfile.TemporaryDirectory() as scratch:
        folders = [(os.environ.get("GITHUB_REF_NAME", "main"), ".")]
        tag = last_release()
        if tag:
            folders.append((tag, os.path.join(scratch, "release")))
            output("git", "worktree", "add", "--quiet", "--detach", folders[1][1], "refs/tags/" + tag)
        else:
            print("no release yet: only this checkout is checked")
        try:
            for name, folder in folders:
                faults, finished = deny(folder)
                failed = failed or not finished
                print("%s: %s" % (name, outcome(faults, finished)))
                for key, fault in faults.items():
                    kept = found.setdefault(key, fault)
                    kept["crates"] = sorted(set(kept["crates"]) | set(fault["crates"]))
                    kept["where"].append(name)
        finally:
            if tag:
                output("git", "worktree", "remove", "--force", folders[1][1])
    with open(path, "w", encoding="utf-8") as f:
        json.dump(found, f, indent=2)
    sys.exit(2 if failed else 1 if found else 0)


def body(key, fault):
    """The text of an issue. The words of the advisory stand in a code block, so they name nobody and link nothing."""
    lines = ["The daily check of the libraries (`.github/workflows/advisories.yml`) found this:", "", "    " + fault["text"], "",
             "- Library: %s" % ", ".join(fault["crates"]), "- Found in: %s" % ", ".join(fault["where"])]
    if key.startswith("RUSTSEC-"):
        lines.append("- Advisory: https://rustsec.org/advisories/%s" % key)
    lines += ["- Severity: %s" % severity(fault["cvss"]), ""]
    return "\n".join(lines + ["SECURITY.md says in how many days a fault of each severity is to be repaired.", ""])


def report(path):
    with open(path, encoding="utf-8") as f:
        found = json.load(f)
    if not found:
        return
    # Only issues this workflow opened count, closed ones too: a title anybody can write must not keep a fault quiet.
    listed = output("gh", "issue", "list", "--state", "all", "--app", "github-actions", "--limit", "1000", "--json", "title")
    titles = [issue["title"] for issue in json.loads(listed)]
    for key, fault in found.items():
        if any(re.search(r"(?<![\w.-])%s(?![\w.-])" % re.escape(key), title) for title in titles):
            print("%s has its issue" % key)
            continue
        print(output("gh", "issue", "create", "--title", fault["title"], "--body", body(key, fault), "--label", "security").strip())


if __name__ == "__main__":
    commands = {"check": check, "report": report}
    if len(sys.argv) != 3 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    commands[sys.argv[1]](sys.argv[2])
