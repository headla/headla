"""The changed functions none of whose mutants compiles (issue #1149): the mutation testing ran no test against a change
of them, so it says nothing about their tests. Each fails the gate, unless `.github/mutants-unviable.txt` lists it
with a reason."""
import json
from pathlib import Path

import merge_gate_listed as reviewed

LIST = ".github/mutants-unviable.txt"


def tested(mutants_out):
    """[(mutant, its result, the path of its log or None)] that `outcomes.json` of cargo-mutants names; none when it cannot be read."""
    try:
        outcomes = json.loads((Path(mutants_out) / "outcomes.json").read_text(errors="replace"))["outcomes"]
        return [(o["scenario"]["Mutant"], o["summary"], o.get("log_path")) for o in outcomes if "Mutant" in o["scenario"]]
    except (OSError, ValueError, KeyError, TypeError):
        return []


def functions(mutants):
    """[function] whose `mutants` are all unviable, as {file, line, col, what, mutants} in the order of the source. A
    mutant outside every function (in a constant) belongs to none."""
    results = {}
    for mutant, result, _ in mutants:
        if mutant.get("function"):
            start = mutant["function"]["span"]["start"]
            key = (mutant["file"], start["line"], start["column"], mutant["function"]["function_name"])
            results.setdefault(key, []).append(result)
    return [{"file": file, "line": str(line), "col": str(col), "what": name, "mutants": len(found)}
            for (file, line, col, name), found in sorted(results.items()) if set(found) == {"Unviable"}]


def verdict(mutants_out, total, list_file):
    """(functions that fail the gate, functions the list excuses, [problems]), the functions as report lines. A
    file that names another number of mutants than the `total` tried is a problem: a function may be missing."""
    mutants = tested(mutants_out)
    problems = []
    if len(mutants) != total:
        problems.append(f"outcomes.json names the function of {len(mutants)} mutants, but {total} were tried")
    found = functions(mutants)
    listed, listed_problems = reviewed.entries(list_file, "function")
    excused, excuse_problems = reviewed.excuse(listed, found, "function", "functions")
    lines = [f"{f['file']}:{f['line']}: {f['what']} ({f['mutants']} tried)" for f in found]
    return ([line for i, line in enumerate(lines) if i not in excused],
            [line for i, line in enumerate(lines) if i in excused], problems + listed_problems + excuse_problems)
