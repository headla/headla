"""Mutation testing of the changed code with cargo-mutants (issue #521), a stage of merge_gate.py.

Only the functions the change touched are mutated (`--in-diff`), each crate built and tested with all its
features (`--all-features`, issue #950), so feature-gated code is tested like any other. A mutant that no test catches ("missed") or
whose tests never finish ("timeout") fails the gate with its file, line, column and change, unless
`.github/mutants-equivalent.txt` lists it with a reason: one line
`<file>:<line>[:<column>]: <change as cargo-mutants says it> # <why no test can tell them apart>`. An entry
excuses one mutant only: without its line it fails the gate, and when it matches more than one, until it names the column.
A result line the gate cannot read, or result files that name another number of mutants than `outcomes.json`
counts, fails the gate too: a survivor must never go uncounted.
cargo-mutants finds files by the `mod` lines of the source. Those of a registry folder are generated, so the scratch
copy shows them to it (merge_gate_registries.py), and a changed file it still does not reach fails the gate before
anything runs (issue #1159, merge_gate_reach.py).
A changed function none of whose mutants compiles fails the gate as well, unless `.github/mutants-unviable.txt` lists it
(issue #1149, merge_gate_unproven.py). So that few are left, a function that returns an alias of `Result` is mutated as one
that returns `Result` (merge_gate_aliases.py), and `.cargo/mutants.toml` names an error to answer.
The mutants run in a scratch copy of the tree in the target directory (issue #566), never in the tree itself:
a run that is stopped part-way (a closed connection, a kill) leaves the tree unchanged. Several mutants run at the
same time, each in a further copy of its own (issue #1063, merge_gate_jobs.py). A second run on the
same checkout fails while the first one lives (merge_gate_scratch.py). A file of the tree that still holds a
cargo-mutants change fails the gate before anything runs.
A mutant whose own crate was not compiled is no result and fails the gate (issue #1233, merge_gate_compiled.py).
A run that met a full disk fails: a build that could not be written counts as unviable, and a test as caught.
"""
import json
import re
from pathlib import Path

import merge_gate_aliases as aliases
import merge_gate_common as common
import merge_gate_compiled as built
import merge_gate_jobs as jobs
import merge_gate_listed as reviewed
import merge_gate_reach as reach
import merge_gate_registries as registries
import merge_gate_scratch as scratch
import merge_gate_unproven as unproven

ORDER = 10
NAME = "mutants"
CHECK = "Mutation testing"

# The file is the shortest prefix before `:<line>:<column>: `, so a path that holds a `:` still parses.
LINE = re.compile(r"^(?P<file>.+?):(?P<line>\d+):(?P<col>\d+): (?P<what>.+)$")
EQUIVALENT = ".github/mutants-equivalent.txt"
KINDS = ("caught", "missed", "timeout", "unviable")
# What cargo-mutants writes into a mutated line; in two parts, so no file of Headla holds it whole.
MARKER = "~ changed by " + "cargo-mutants ~"
FULL_DISK = "No space left on device"


def outcomes(mutants_out):
    """({caught, missed, timeout, unviable: [mutant]}, [problems]) of cargo-mutants' text files; a line that
    does not parse is a problem, never skipped. In the order of the source: jobs end in any order."""
    found, problems = {}, []
    for kind in KINDS:
        path = Path(mutants_out) / f"{kind}.txt"
        lines = path.read_text(errors="replace").splitlines() if path.is_file() else []
        found[kind] = []
        for n, raw in ((n, raw.strip()) for n, raw in enumerate(lines, 1)):
            match = LINE.match(raw)
            if match:
                found[kind].append({**match.groupdict(), "name": raw, "what": aliases.source_name(match["what"])})
            elif raw:
                problems.append(f"{path.name}:{n} is not a mutant the gate can read: {raw[:300]}")
        found[kind].sort(key=lambda m: (m["file"], int(m["line"]), int(m["col"]), m["what"]))
    return found, problems


def count_problems(mutants_out, found):
    """[problem] when the result files name another number of mutants than `outcomes.json` counts."""
    try:
        total = json.loads((Path(mutants_out) / "outcomes.json").read_text(errors="replace")).get("total_mutants")
    except (OSError, ValueError, AttributeError):
        total = None
    if not isinstance(total, int) or isinstance(total, bool):
        return ["outcomes.json gives no total_mutants, so the gate cannot tell whether every mutant is counted"]
    named = sum(len(v) for v in found.values())
    if named != total:
        return [f"outcomes.json counts {total} mutants, but the result files name {named}"]
    return []


def full_disk_problems(mutants_out):
    """[problem] for every build and test log of the run that says the disk was full."""
    logs = sorted((Path(mutants_out) / "log").glob("*.log"))
    return [f"{log.name}: the disk was full, so the run proves nothing: free some space, then run the gate again"
            for log in logs if FULL_DISK in log.read_text(errors="replace")]


def without_a_result(mutants_out, found):
    """({kind: [mutant]} of the mutants whose crate was compiled, [report line] of the others)."""
    why = built.not_compiled(mutants_out)
    lines = [f"{shown(m)} ({why[m['name']]})" for kind in KINDS for m in found[kind] if m["name"] in why]
    return {kind: [m for m in found[kind] if m["name"] not in why] for kind in KINDS}, lines


def shown(mutant):
    return f"{mutant['file']}:{mutant['line']}:{mutant['col']}: {mutant['what']}"


def verdict(mutants_out, equivalent_file, unviable_file):
    """The result of one run: counts, the survivors, timeouts and unproven functions that fail, and what the two
    reviewed lists excuse."""
    if not (Path(mutants_out) / "outcomes.json").is_file():
        raise common.GateError(f"cargo mutants wrote no results in {mutants_out}")
    found, problems = outcomes(mutants_out)
    problems += count_problems(mutants_out, found) + full_disk_problems(mutants_out)
    tried = sum(len(v) for v in found.values())
    found, not_compiled = without_a_result(mutants_out, found)
    listed, listed_problems = reviewed.entries(equivalent_file, needs_line=True)
    survivors = [{**m, "kind": kind} for kind in ("missed", "timeout") for m in found[kind]]
    excused_at, excuse_problems = reviewed.excuse(listed, survivors)
    unviable_only, unviable_listed, function_problems = unproven.verdict(mutants_out, tried, unviable_file)
    problems += listed_problems + excuse_problems + function_problems
    left = [m for i, m in enumerate(survivors) if i not in excused_at]
    missed = [shown(m) for m in left if m["kind"] == "missed"]
    timeout = [shown(m) for m in left if m["kind"] == "timeout"]
    excused = [shown(survivors[i]) for i in sorted(excused_at)]
    return {
        "ok": not (missed or timeout or not_compiled or unviable_only or problems),
        "tried": tried,
        "caught": len(found["caught"]),
        "unviable": len(found["unviable"]),
        "timeouts": len(found["timeout"]),
        "survived": len(found["missed"]),
        "not_compiled": not_compiled,
        "missed": missed,
        "timeout": timeout,
        "excused": excused,
        "unviable_only": unviable_only,
        "unviable_listed": unviable_listed,
        "problems": problems,
    }


def share(part, whole):
    return f"{round(100 * part / whole) if whole else 0} %"


def summary(result):
    if result.get("skipped"):
        return f"{CHECK}: {result['skipped']}."
    return (
        f"{CHECK}: {result['tried']} mutants tried, {result['caught']} caught, {result['unviable']} unviable, "
        f"{result['timeouts']} timed out, {result['survived']} survived "
        f"({len(result['excused'])} listed as equivalent), "
        f"{len(result['not_compiled'])} without a result (crate not compiled); "
        f"{share(result['unviable'], result['tried'])} of the mutants did not compile."
    )


def details(result):
    """The lines under the summary: the jobs, what fails the gate, and what the reviewed list excuses."""
    lines = [f"ran {result['jobs']}"] if result.get("jobs") else []
    lines += [f"survived (no test failed): {m}" for m in result.get("missed", [])]
    lines += [f"timed out (no test finished): {m}" for m in result.get("timeout", [])]
    lines += [f"not compiled (its tests ran on the unchanged code): {m}" for m in result.get("not_compiled", [])]
    lines += [f"no mutant compiles, so nothing proves its tests (see {unproven.LIST}): {f}"
              for f in result.get("unviable_only", [])]
    lines += [f"listed as equivalent: {m}" for m in result.get("excused", [])]
    lines += [f"listed as a function without a mutant that compiles: {f}" for f in result.get("unviable_listed", [])]
    return lines + list(result.get("problems", []))


def verdict_command(paths, equivalent, unviable):
    """`merge_gate.py mutants-verdict MUTANTS_OUT [--equivalent FILE] [--unviable FILE]`: the verdict on a finished run."""
    if len(paths) != 1:
        raise common.GateError("usage: merge_gate.py mutants-verdict MUTANTS_OUT [--equivalent FILE] [--unviable FILE]")
    return verdict(Path(paths[0]), equivalent, unviable)


def new_file_diffs():
    """The diff of every untracked Rust file (all its lines added), so its functions are mutated too."""
    text = ""
    for path in (p for p in common.untracked_files() if p.endswith(".rs")):
        text += common.git("diff", "--no-index", "--", "/dev/null", path, ok=(0, 1))
    return text


def mutate(diff, touched, texts, out_dir):
    """Run cargo-mutants on `diff`, the change of the product files `touched`, in a scratch copy of the tree, never in
    the tree itself, or with several jobs in copies of that copy; (exit code, its output, what the report says about
    the jobs). The files `texts` hold that text there (merge_gate_aliases.py), and the registry folders show their
    modules (merge_gate_registries.py). git in the copy does not reach the repository around it
    (GIT_CEILING_DIRECTORIES), so it sees the copy as the tree it is."""
    tree = scratch.scratch_tree()
    # `--all-features` (issue #950): code behind an optional feature and its tests are built and run, so its
    # mutants are caught like any other, never left as survivors no test could see.
    chosen = ["--colors", "never", "--all-features"]
    for folder in common.NOT_GATED:
        chosen += ["--exclude", f"{folder}**"]
    # The target directory as an absolute path: cargo runs in the copy, where a relative one would point elsewhere.
    env = {**common.cargo_env(), "CARGO_TARGET_DIR": str(tree.parent),
           "GIT_CEILING_DIRECTORIES": str(tree.parent)}
    with scratch.held(tree, registries.with_modules(texts)):
        reach.require(tree, touched, chosen, env)
        chosen += ["--in-diff", str(diff)]
        number, note = jobs.choose(tree, chosen, env)
        args = [*chosen, "--output", str(out_dir), "--no-shuffle"]
        if number == 1:
            command = ["cargo", "mutants", "--in-place", "--dir", str(tree), *args]
        else:
            command, env = jobs.job_run(tree, number, args, env)
        return *scratch.run_in(tree, command, env), note


def marked_files():
    """The files of the tree (tracked ones and new ones git does not ignore) that still hold a change of
    cargo-mutants, as a run of an older gate that was stopped part-way could leave them."""
    said = common.git("grep", "-l", "-z", "-F", "--untracked", "-e", MARKER, ok=(0, 1))
    return sorted(p for p in said.split("\0") if p.strip())


def stage(mb, out_dir):
    """Run cargo-mutants on the change since `mb`; its result. A file that still holds a mutant fails first."""
    marked = marked_files()
    if marked:
        problems = [f"{p} still holds a change of cargo-mutants: restore it (`git checkout -- {p}`) or remove "
                    "the change by hand" for p in marked]
        return {"ok": False, "skipped": "not run, the tree holds a mutant", "problems": problems}
    touched = [p for p in common.changed_files(mb) if common.gated_source(p)]
    if not touched:
        return {"ok": True, "skipped": "no product Rust code changed"}
    out_dir.mkdir(parents=True, exist_ok=True)
    diff = out_dir / "change.diff"
    # `--no-renames`, as in changed_files: a renamed file is a whole new file, so its hunks match its lines.
    change = common.git("diff", "--no-renames", mb, "--", "*.rs") + new_file_diffs()
    texts = aliases.rewritten(touched)
    diff.write_text(aliases.rewritten_diff(change, texts))
    code, said, note = mutate(diff, touched, texts, out_dir)
    (out_dir / "cargo-mutants.log").write_text(said)
    if code not in (0, 2, 3):
        raise common.GateError(f"cargo mutants stopped (exit {code}): {said.strip()[-800:]}")
    if code == 0 and not (out_dir / "mutants.out" / "outcomes.json").is_file():
        return {"ok": True, "skipped": "the change holds no code cargo-mutants can mutate"}
    root = common.root()
    return {**verdict(out_dir / "mutants.out", root / EQUIVALENT, root / unproven.LIST), "jobs": note}
