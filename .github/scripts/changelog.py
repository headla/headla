#!/usr/bin/env python3
"""The change log is written one file per change (issue #295), so two branches never touch the same lines of CHANGELOG.md.

A change is a file `changelog.d/<issue>-<slug>.<section>.md` that holds the text of its entry (a list item that starts with `- `), where the
section is one of: added, changed, deprecated, fixed, security, accessibility, breaking. At a release the entries are written into CHANGELOG.md, under
`## Unreleased`, in the section of each file, and the files go.

    python3 .github/scripts/changelog.py check      # every file is named and written as it should be (exit 1 when not)
    python3 .github/scripts/changelog.py release    # write the entries into CHANGELOG.md and take the files away
    python3 .github/scripts/changelog.py release --root DIR   # the same, for the tree in DIR (the tests use it)
"""
import os
import re
import sys

SECTIONS = {
    "added": "Added",
    "changed": "Changed",
    "deprecated": "Deprecated",
    "fixed": "Fixed",
    "security": "Security",
    "accessibility": "Accessibility and layout",
    "breaking": "Breaking changes",
}
NAME = re.compile(r"^(\d+)-([a-z0-9][a-z0-9-]*)\.(%s)\.md$" % "|".join(SECTIONS))
SKIPPED = {"README.md", ".gitkeep"}


def fragments(root):
    """(name, section, text) of every file of changelog.d, in name order, and the problems found."""
    folder = os.path.join(root, "changelog.d")
    found, problems = [], []
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if name in SKIPPED:
            continue
        match = NAME.match(name)
        if not match:
            problems.append("%s: the name has to be <issue>-<slug>.<%s>.md" % (name, "|".join(SECTIONS)))
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            text = f.read().strip("\n")
        if not text.startswith("- ") or "\n- " in text:
            problems.append("%s: it holds one list item, written `- ` and then the text" % name)
            continue
        found.append((name, SECTIONS[match.group(3)], text))
    return found, problems


def new_heading(lines, start, end, section):
    """Write the missing heading of `section` before the first heading of Unreleased that comes after it in SECTIONS (at the end when none
    does) and return its line. A heading that is not one of SECTIONS counts as last."""
    order = list(SECTIONS.values())
    rank = lambda h: order.index(h) if h in order else len(order)
    after = next((i for i in range(start + 1, end) if lines[i].startswith("### ") and rank(lines[i][4:]) > rank(section)), None)
    if after is not None:
        lines[after:after] = ["### " + section, ""]
        return after
    at = end
    while at > start + 1 and lines[at - 1] == "":
        at -= 1
    lines[at:at] = ["", "### " + section]
    return at + 1


def release(root):
    """Write the entries into the Unreleased part of CHANGELOG.md; the names of the files that were written."""
    found, problems = fragments(root)
    if problems:
        raise SystemExit("\n".join(problems))
    path = os.path.join(root, "CHANGELOG.md")
    with open(path, encoding="utf-8") as f:
        lines = f.read().split("\n")
    start = next(i for i, l in enumerate(lines) if l.startswith("## Unreleased"))
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    for name, section, text in reversed(found):
        heading = "### " + section
        at = next((i for i in range(start + 1, end) if lines[i] == heading), None)
        if at is None:
            at = new_heading(lines, start, end, section)
            end += 2
        lines[at + 1:at + 1] = text.split("\n")
        end += len(text.split("\n"))
    with open(path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines))
    for name, _, _ in found:
        os.unlink(os.path.join(root, "changelog.d", name))
    return [n for n, _, _ in found]


def main(argv):
    root = os.getcwd()
    if "--root" in argv:
        root = argv[argv.index("--root") + 1]
    command = argv[1] if len(argv) > 1 else "check"
    if command == "check":
        _, problems = fragments(root)
        print("\n".join(problems))
        return 1 if problems else 0
    if command == "release":
        print("\n".join(release(root)))
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
