"""The baselines only shrink (issue #629), a stage of merge_gate.py.

Each architecture check compares the code with the baseline file of its own tree (crates/arch/src/baseline.rs,
crates/arch/src/duplication/ledger.rs), so a change could add an offender and its baseline line together. This
stage compares every `crates/arch/baselines/*.txt` of the tree with the same file at the merge base and fails,
naming the file and line, when a line is new, when an entry's `, <n> times` count rose, or when the
`total: <n> lines` value rose. A key held more than once is compared line by line, in order (issue #725); when
the branch holds fewer lines of it, each kept line meets the base figure that lets the fewest rise (issue #775). A
baseline file the base does not hold is all new lines. A removed line or a lower figure passes; comment and blank
lines are ignored. The base copy is git's stdout only, so a git message on stderr is never a base line.
"""
import re
from collections import Counter, defaultdict
from pathlib import Path

import merge_gate_common as common

ORDER = 20
NAME = "baselines"
CHECK = "Baselines"

FOLDER = "crates/arch/baselines"
TOTAL = re.compile(r"^total: (?P<n>\d+) lines$")
TIMES = re.compile(r"^(?P<key>.+), (?P<n>\d+) times$")


def entries(text):
    """[(line number, key, figure)] of a baseline text: the total as key None, an entry as its text without its
    `, <n> times` (figure n, else 1). Comment and blank lines are left out."""
    found = []
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        total, times = TOTAL.match(line), TIMES.match(line)
        if total:
            found.append((n, None, int(total["n"])))
        elif times:
            found.append((n, times["key"].strip(), int(times["n"])))
        else:
            found.append((n, line, 1))
    return found


def grown(path, base_text, text):
    """[problem] for each line of `text` that is new or holds a higher figure than `base_text`. A key held more
    than once is matched in order with the base's lines of that key (`matched`); its lines past the base's count
    are new."""
    figures, kept = defaultdict(list), defaultdict(list)
    for _, key, value in entries(base_text):
        figures[key].append(value)
    for n, key, value in entries(text):
        kept[key].append((n, value))
    problems, lines = [], text.splitlines()
    for key, held in kept.items():
        base = figures[key]
        pairs = zip(held, matched(base, [value for _, value in held[:len(base)]]))
        for (n, value), was in pairs:
            if value > was and key is None:
                problems.append((n, f"{path}:{n}: the total rose from {was} to {value} lines"))
            elif value > was:
                problems.append((n, f"{path}:{n}: `{key}` rose from {was} to {value} times"))
        problems += [(n, f"{path}:{n}: new line `{lines[n - 1].strip()}`") for n, _ in held[len(base):]]
    return [problem for _, problem in sorted(problems)]


def matched(base, values):
    """The base figure each of `values` is compared with: an in-order pick of len(values) figures from `base`
    (never fewer) with the fewest rises, the later figure on a tie. With equal counts the k-th line meets the
    base's k-th (issue #725); a removed earlier line leaves the kept ones their own base figures (issue #775)."""
    m, n = len(values), len(base)
    rises = [[m + 1] * (n + 1) for _ in range(m)] + [[0] * (n + 1)]
    for i in range(m - 1, -1, -1):
        for j in range(n - 1, -1, -1):
            rises[i][j] = min((values[i] > base[j]) + rises[i + 1][j + 1], rises[i][j + 1])
    picked, j = [], 0
    for i in range(m):
        while j + m - i < n and rises[i][j + 1] == rises[i][j]:
            j += 1
        picked.append(base[j])
        j += 1
    return picked


def base_files(mb):
    """The baseline files the merge base holds."""
    listed = common.git("ls-tree", "--name-only", f"{mb}:{FOLDER}") if has_folder(mb) else ""
    return {f"{FOLDER}/{name}" for name in listed.splitlines() if name.endswith(".txt")}


def has_folder(mb):
    code, _ = common.run(["git", "cat-file", "-e", f"{mb}:{FOLDER}"])
    return code == 0


def stage(mb, out_dir):
    """Compare every baseline file of the tree with its copy at `mb`; the result."""
    at_base = base_files(mb)
    paths = sorted(p.as_posix() for p in Path(FOLDER).glob("*.txt") if p.is_file())
    problems = []
    for path in paths:
        base_text = common.git("show", f"{mb}:{path}") if path in at_base else ""
        problems += grown(path, base_text, Path(path).read_text(errors="replace"))
    return {"ok": not problems, "compared": len(paths), "problems": problems}


def summary(result):
    if result.get("skipped"):
        return f"{CHECK}: {result['skipped']}."
    grew = len(result["problems"])
    if not grew:
        return f"{CHECK}: {result['compared']} files compared with the merge base, none grew."
    return (f"{CHECK}: {result['compared']} files compared with the merge base, {grew} lines grew "
            "(fix the code; never add to a baseline).")


def details(result):
    return list(result.get("problems", []))
