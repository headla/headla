"""The reviewed lists of what the mutation testing of the merge gate lets pass, each line with its reason.

`.github/mutants-equivalent.txt` names mutants no test can tell from the code (issue #521), and
`.github/mutants-unviable.txt` names functions none of whose mutants compiles (issue #1149). A line of either is
`<file>[:<line>[:<column>]]: <what> # <reason>`, where `what` is a change or a function, and excuses one only. An
equivalent mutant has to name its line (issue #1233): without it, the entry would excuse the change on every line of the file.
"""
import re
from pathlib import Path

# The file is the shortest prefix before `:<line>:<column>: `, so a path that holds a `:` still parses.
ENTRY = re.compile(r"^(?P<file>.+?)(?::(?P<line>\d+)(?::(?P<col>\d+))?)?: (?P<what>.+)$")


def entries(path, what="change", needs_line=False):
    """([entry], [problems]) of the reviewed list `path`; an entry is {file, line, col, what, at} (line and column may be
    None). A line without its file and its `what`, or without a reason, is a problem, and so is one without
    its line when `needs_line`."""
    listed, problems = [], []
    text = Path(path).read_text(errors="replace") if path and Path(path).is_file() else ""
    form = f"(write `<file>{':<line>' if needs_line else ''}: <{what}> # <reason>`)"
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        entry, _, reason = line.partition(" # ")
        match = ENTRY.match(entry.strip())
        if not match or not match["what"].strip():
            problems.append(f"{path}:{n} does not name the file and the {what} {form}")
            continue
        if not reason.strip():
            problems.append(f"{path}:{n} has no reason {form}")
            continue
        if needs_line and not match["line"]:
            problems.append(f"{path}:{n} names no line {form}")
            continue
        fields = {k: (v.strip() if v else None) for k, v in match.groupdict().items()}
        listed.append({**fields, "at": f"{path}:{n}"})
    return listed, problems


def excuse(listed, found, what="change", many="mutants"):
    """({index of each of `found` a listed entry excuses}, [problems]); an entry that matches more than one of them
    excuses none."""
    excused, problems = set(), []
    for entry in listed:
        hits = [i for i, m in enumerate(found) if m["file"] == entry["file"] and m["what"] == entry["what"]
                and entry["line"] in (None, m["line"]) and entry["col"] in (None, m["col"])]
        if len(hits) > 1:
            where = ", ".join(f"{found[i]['line']}:{found[i]['col']}" for i in hits)
            problems.append(f"{entry['at']} matches {len(hits)} {many} (at {where}); name the one it excuses "
                            f"as `<file>:<line>: <{what}>` (or `<file>:<line>:<column>: <{what}>`)")
            continue
        excused.update(hits)
    return excused, problems
