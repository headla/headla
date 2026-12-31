#!/usr/bin/env python3
"""Stands in for `cargo` in a merge gate run with several jobs (issue #1063): cargo-mutants starts it in the copy of
a job, and it runs the real cargo with the target folder and the database of that job (merge_gate_jobs.py).

A job builds every crate of the workspace itself: a generated file can name the folder it was made in, so a build
taken from another copy could read the mutants of that copy. The crates from outside the workspace never change, so
the builds of those are shared as hard links: the first job, which builds and tests the unchanged tree before any
mutant, takes the ones the shared target folder holds, and the other jobs take the ones the first job used.
"""
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # no __pycache__ next to the scripts

import merge_gate_common as common  # noqa: E402
import merge_gate_jobs as jobs  # noqa: E402
import merge_gate_scratch as scratch  # noqa: E402


def claim(home, copy):
    """(number of the job that works in the folder `copy` of `home`, whether this is its first cargo run). A new
    copy takes the first job no other one has, by making its file, which only one process can."""
    for number in range(1, len(list(home.glob("job-*"))) + 1):
        owner = home / f"job-{number}/copy"
        try:
            with open(owner, "x") as file:
                file.write(copy)
            return number, True
        except FileExistsError:
            if owner.read_text() == copy:
                return number, False
    raise common.GateError(f"more copies than jobs in {home}")


def target(home, number):
    return home / f"job-{number}/target"


def job_env(env, tmpdir):
    """The environment `env` without what only the gate's own processes use, and with its TMPDIR back."""
    env = {k: v for k, v in env.items() if k not in ("CARGO", "TMPDIR", jobs.WISH, jobs.TREE, jobs.TMPDIR)}
    return {**env, "TMPDIR": tmpdir} if tmpdir else env


def outside_crates(tree):
    """The names of the crates `tree` uses that come from a registry or a git repository, not from its own files."""
    code, said, _ = common.run_apart(["cargo", "metadata", "--all-features", "--format-version", "1"], cwd=tree)
    packages = json.loads(said)["packages"] if code == 0 else []
    ours = {package["name"] for package in packages if not package["source"]}
    return {package["name"] for package in packages} - ours


def link_builds(names, source, to):
    """Give the target folder `to` the builds of the crates `names` in the target folder `source`, as hard links with
    their file times, which cargo compares. Cargo keeps one folder per build (`debug/build/<crate>/<hash>`, with its
    fingerprint in it); where it does not, nothing is taken and the job builds all."""
    for name in sorted(names):
        for build in (source / "debug/build" / name).glob("*"):
            own = to / build.relative_to(source)
            if own.exists() or not (build / "fingerprint").is_dir():
                continue
            try:
                shutil.copytree(build, own, symlinks=True, copy_function=os.link)
            except (OSError, shutil.Error):
                # Another build of the shared folder can remove a file meanwhile: no half build stays.
                shutil.rmtree(own, ignore_errors=True)


def first_build(tree, home, args, env):
    """The build of the unchanged tree by the first job; the other jobs then get the outside crates it used. The exit
    code of the build."""
    names = outside_crates(tree)
    link_builds(names, tree.parent, target(home, 1))
    code = subprocess.run(["cargo", *args], env=env).returncode
    if code != 0:
        return code
    for number in range(2, len(list(home.glob("job-*"))) + 1):
        link_builds(names, target(home, 1), target(home, number))
    return code


def main(args):
    tree, cwd = Path(os.environ[jobs.TREE]), Path.cwd()
    env = job_env(os.environ, os.environ[jobs.TMPDIR])
    home = scratch.jobs_folder(tree)
    cargo = ["cargo", *args]
    if home in cwd.parents:
        copy = home / cwd.relative_to(home).parts[0]
        number, first = claim(home, copy.name)
        env["CARGO_TARGET_DIR"] = str(target(home, number))
        env["DATABASE_URL"] = jobs.database_url(jobs.database_of(env), number)
        if first and number == 1:
            return first_build(tree, home, args, env)
    os.execvpe("cargo", cargo, env)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
