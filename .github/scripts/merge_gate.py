#!/usr/bin/env python3
"""The merge gate's proof that the tests catch faults (issue #521); `.github/scripts/merge-gate.sh` runs it.

  merge_gate.py all [--base REF] [--out DIR]
                    every stage, then the report; exit 1 when one fails
  merge_gate.py STAGE [--base REF] [--out DIR]     one stage (`mutants`, `baselines`)
  merge_gate.py STAGE-verdict FILES... [--equivalent FILE] [--unviable FILE]
                    the verdict of a stage on results already written (`mutants-verdict MUTANTS_OUT`)
  merge_gate.py report DIR          the Markdown report of the results in DIR (also written to DIR/report.md)
  merge_gate.py pr-body DIR BODY.md put DIR/report.md into the pull request text BODY.md (replaced on the next
                                    run); exit 1 when there is no report, so a merge without the figures stops
  merge_gate.py require-figures BODY.md
                                    exit 1 unless BODY.md holds one figures block with a line of every stage
  merge_gate.py stop-left           stop the tool a killed gate run left working in this checkout's scratch copy
                                    (the finish step runs it); nothing to do when there is none

The stages are a registry: each is one module in merge_gate_stages/ with ORDER, NAME, CHECK (the words of its
report line), stage(merge_base, out_dir), summary(result) and details(result), and optionally
verdict_command(paths, equivalent, unviable). A new stage is a new module there; nothing here lists them.
The base is HEADLA_GATE_BASE or origin/main; the results go to shots/merge-gate. Exit 2: a command could not run.
"""
import argparse
import importlib.util
import os
import shutil
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # no __pycache__ next to the scripts
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import merge_gate_common as common  # noqa: E402
import merge_gate_scratch as scratch  # noqa: E402


def load_stages():
    """{name: module} of every stage module in merge_gate_stages/, in their ORDER."""
    modules = []
    for path in sorted((HERE / "merge_gate_stages").glob("*.py")):
        if path.name.startswith("_"):
            continue
        spec = importlib.util.spec_from_file_location(f"merge_gate_stage_{path.stem}", path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        modules.append(module)
    return {m.NAME: m for m in sorted(modules, key=lambda m: m.ORDER)}


STAGES = load_stages()


def report(out_dir):
    lines = ["## Merge gate: are the tests proven?", ""]
    for name, module in STAGES.items():
        result = common.read_result(out_dir, name)
        if result is None:
            lines.append(f"- {module.CHECK}: did not run.")
            continue
        mark = "passed" if result["ok"] else "FAILED"
        lines.append(f"- **{mark}** {module.summary(result)}")
        lines += [f"  - {line}" for line in module.details(result)]
    text = "\n".join(lines) + "\n"
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "report.md").write_text(text)
    return text


START, END = "<!-- merge-gate figures -->", "<!-- end of merge-gate figures -->"


def broken_block(body):
    """Why the figures markers in a pull request text do not make one whole block, or None."""
    if (START in body) != (END in body):
        return "holds only one of the two figures markers"
    if body.count(START) > 1 or body.count(END) > 1:
        return "holds more than one figures block"
    if START in body and body.index(START) > body.index(END):
        return "holds the end marker before the start of the figures"
    return None


def pr_body(out_dir, body_file):
    """Put the report of `out_dir` into the pull request text `body_file`, replacing an earlier one."""
    report_file = Path(out_dir) / "report.md"
    if not report_file.is_file():
        print(f"no merge gate report in {out_dir}: run .github/scripts/merge-gate.sh first", file=sys.stderr)
        return 1
    body = Path(body_file).read_text() if Path(body_file).is_file() else ""
    broken = broken_block(body)
    if broken:
        print(f"{body_file} {broken}: remove the broken block by hand, then run pr-body again", file=sys.stderr)
        return 1
    if START in body:
        body = body[: body.index(START)].rstrip("\n") + body[body.index(END) + len(END):]
    block = f"{START}\n{report_file.read_text().rstrip()}\n{END}\n"
    Path(body_file).write_text(f"{body.rstrip()}\n\n{block}" if body.strip() else block)
    return 0


def require_figures(body_file):
    """0 when the pull request text holds one figures block with a line of every stage, else 1 and why."""
    body = Path(body_file).read_text() if Path(body_file).is_file() else ""
    whole = START in body and broken_block(body) is None
    block = body[body.index(START): body.index(END)] if whole else ""
    missing = [m.CHECK for m in STAGES.values() if m.CHECK not in block]
    if not block or missing:
        print(f"no merge gate figures in {body_file} (missing: {', '.join(missing) or 'a whole block'}): run "
              ".github/scripts/merge-gate.sh, then merge_gate.py pr-body shots/merge-gate BODY.md", file=sys.stderr)
        return 1
    return 0


# What a stage can raise besides GateError when a tool writes something unexpected: the stage fails with that
# text, never a traceback.
BROKEN = (common.GateError, OSError, ValueError, KeyError, IndexError, TypeError)


def clear(out_dir):
    """Remove what an earlier run wrote into `out_dir` (only the gate's own files and folders), so no figure of
    that run reaches the pull request when a stage of this one breaks."""
    (out_dir / "report.md").unlink(missing_ok=True)
    for name in STAGES:
        (out_dir / f"{name}.json").unlink(missing_ok=True)
        if (out_dir / name).is_dir():
            shutil.rmtree(out_dir / name)
        else:
            (out_dir / name).unlink(missing_ok=True)


def run_stages(names, args):
    failed = False
    for name in names:
        try:
            result = STAGES[name].stage(common.merge_base(args.base), args.out / name)
        except BROKEN as e:
            text = str(e) if isinstance(e, common.GateError) else f"{type(e).__name__}: {e}"
            result = {"ok": False, "skipped": "could not run", "problems": [text]}
        common.write_result(args.out, name, result)
        failed = failed or not result["ok"]
    print(report(args.out))
    print("MERGE_GATE_FAILED" if failed else "MERGE_GATE_OK")
    return 1 if failed else 0


def parse(argv):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("command")
    p.add_argument("paths", nargs="*")
    p.add_argument("--base", default=os.environ.get("HEADLA_GATE_BASE", "origin/main"))
    p.add_argument("--out", type=Path, default=None)
    p.add_argument("--equivalent", default=None)
    p.add_argument("--unviable", default=None)
    return p.parse_args(argv)


def verdict(module, args):
    result = module.verdict_command(args.paths, args.equivalent, args.unviable)
    print("\n".join([module.summary(result), *(f"  {line}" for line in module.details(result))]))
    return 0 if result["ok"] else 1


def files_command(args):
    """The commands on files already written (a stage's verdict, the report, pr-body, require-figures), and
    stop-left."""
    verdicts = {f"{n}-verdict": m for n, m in STAGES.items() if hasattr(m, "verdict_command")}
    if args.command in verdicts:
        return verdict(verdicts[args.command], args)
    if args.command == "report" and len(args.paths) == 1:
        print(report(Path(args.paths[0])))
        return 0
    if args.command == "pr-body" and len(args.paths) == 2:
        return pr_body(*args.paths)
    if args.command == "require-figures" and len(args.paths) == 1:
        return require_figures(args.paths[0])
    if args.command == "stop-left" and not args.paths:
        scratch.stop_left_tool(scratch.scratch_tree())
        return 0
    print(__doc__, file=sys.stderr)
    return 2


def main(argv):
    args = parse(argv)
    # Resolved before the chdir below: a relative --out is the caller's folder, not the repository root's.
    args.out = args.out.resolve() if args.out else None
    try:
        if args.command not in ("all", *STAGES):
            return files_command(args)
        os.chdir(common.root())
    except BROKEN as e:
        print(e, file=sys.stderr)
        return 2
    args.out = (args.out or Path("shots/merge-gate")).resolve()
    if args.command == "all":
        clear(args.out)
    return run_stages(list(STAGES) if args.command == "all" else [args.command], args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
