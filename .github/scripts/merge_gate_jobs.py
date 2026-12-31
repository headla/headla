"""How many mutants the merge gate tests at the same time, and what each job has of its own (issue #1063).

With more than one job, cargo-mutants makes a copy of the scratch copy for each (in `<scratch copy>.jobs`, removed
after the run) and hands the next mutant to the job that is free. `merge_gate_job_cargo.py` stands in for `cargo`
there and gives each copy its own target folder, where only the crates from outside the workspace are shared, and its
own database: every project of one database shares the functions of its `auth` schema, so a mutant of one job would
change the answers of the tests of another. With one job the mutants run in the scratch copy itself, with the shared target folder and its warm build.
"""
import os
import re
import shutil
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit, urlunsplit

import merge_gate_common as common
import merge_gate_scratch as scratch

MOST = 4
# Fewer mutants than this run one after another, with the warm build of the shared target folder: each of several jobs
# builds every crate of the workspace first (minutes for a big crate), which costs more than it saves.
FEW = 20
# The cores one job needs to build and test at about the speed of a lone one.
CORES = 4
# The free disk one job needs, in bytes: the tests of the biggest library crates build to 6 GB, those of the server,
# which builds the web admin too, to 14 GB.
ROOM = 8 << 30
SERVER, SERVER_ROOM = "crates/server/", 16 << 30
# The number of jobs to use instead of the gate's own choice; the disk is then not checked beforehand.
WISH = "HEADLA_GATE_JOBS"
# The database the tests use when DATABASE_URL is not set: DEFAULT_DATABASE_URL of crates/db/src/pool.rs, which
# crates/arch/tests/merge_gate_jobs.rs compares it with.
DEFAULT_DATABASE_URL = "postgres://postgres@localhost:5432/headla"
# What the gate tells merge_gate_job_cargo.py: the scratch copy, and the TMPDIR of the gate itself.
TREE, TMPDIR = "HEADLA_GATE_JOBS_TREE", "HEADLA_GATE_JOBS_TMPDIR"


def plan(listed, cores, free, wish=""):
    """(number of jobs, the report line that says so and why) for the mutants `listed` (one line each, its file
    first) on a machine with `cores` and `free` bytes of disk."""
    if wish:
        if wish not in [str(n) for n in range(1, MOST + 1)]:
            raise common.GateError(f"{WISH} is not a whole number from 1 to {MOST}")
        return int(wish), f"{counted(int(wish))} ({WISH})"
    if len(listed) < FEW:
        return 1, f"{counted(1)}: {len(listed)} mutants are too few to be worth more builds"
    wanted = max(1, min(MOST, cores // CORES))
    if wanted == 1:
        return 1, f"{counted(1)}: the machine has {cores} cores, and each job needs {CORES}"
    room = max(ROOM, SERVER_ROOM) if any(m.startswith(SERVER) for m in listed) else ROOM
    jobs = max(1, min(wanted, free // room))
    if jobs < wanted:
        return jobs, (f"{counted(jobs)}: the free disk space ({free >> 30} GB) has no room for {wanted} copies "
                      f"of {room >> 30} GB")
    return jobs, counted(jobs)


def counted(jobs):
    return f"{jobs} job" if jobs == 1 else f"{jobs} jobs"


def choose(tree, args, env):
    """`plan` for the mutants that `args` (cargo-mutants' choice of them) names in the copy `tree`; one job when
    the jobs cannot each have a database of their own."""
    # A listing that fails counts as no mutants: the run itself then fails with cargo-mutants' own words.
    code, listed, _ = common.run_apart(["cargo", "mutants", "--list", *args], cwd=tree, env=env)
    mutants = listed.splitlines() if code == 0 else []
    jobs, note = plan(mutants, os.cpu_count() or 1, shutil.disk_usage(tree).free, os.environ.get(WISH, ""))
    if jobs > 1 and not make_databases(database_of(os.environ), jobs):
        return 1, f"{counted(1)}: no database of its own for each job could be made beside the one of DATABASE_URL"
    return jobs, note


def database_of(env):
    """The address of the database the tests use in the environment `env`, by the rule of the tests themselves: the
    default counts only when DATABASE_URL is not set, not when it is empty."""
    return env.get("DATABASE_URL", DEFAULT_DATABASE_URL)


def database_url(url, number):
    """The address `url` with the database of job `number` in place of its own."""
    parts = urlsplit(url)
    return urlunsplit(parts._replace(path=f"{parts.path}_gate_{number}"))


def make_databases(url, jobs):
    """Make the database of every job on the server of `url` where it is not there yet; whether all are there. A
    commit there does not wait for the disk (the data is thrown away), so the jobs do not queue for it.
    An empty address names no database, so no job can have one beside it."""
    if not url:
        return False
    try:
        env = {**os.environ, **server(url)}
    except ValueError:
        return False
    psql = ["psql", "-X", "-w", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-c"]
    for number in range(1, jobs + 1):
        name = unquote(urlsplit(database_url(url, number)).path[1:])
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,63}", name):
            return False
        code, there, _ = common.run_apart([*psql, f"SELECT 1 FROM pg_database WHERE datname = '{name}'"], env=env)
        if code == 0 and not there.strip():
            code, _, _ = common.run_apart([*psql, f'CREATE DATABASE "{name}"'], env=env)
        if code == 0:
            code, _, _ = common.run_apart([*psql, f'ALTER DATABASE "{name}" SET synchronous_commit = off'], env=env)
        if code != 0:
            return False
    return True


def server(url):
    """The address `url` as the variables psql reads, so its password is in no process list."""
    parts = urlsplit(url)
    said = {"PGHOST": parts.hostname, "PGPORT": parts.port, "PGUSER": parts.username, "PGPASSWORD": parts.password,
            "PGDATABASE": parts.path[1:], "PGSSLMODE": parse_qs(parts.query).get("sslmode", [""])[0]}
    return {key: unquote(str(value)) for key, value in said.items() if value}


def job_run(tree, jobs, args, env):
    """(command, environment) of cargo-mutants on `args` with `jobs` jobs, each in a copy of `tree`."""
    # cargo-mutants itself, not `cargo mutants`: cargo would set CARGO to itself over the stand-in.
    tool = shutil.which("cargo-mutants") or str(
        Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo") / "bin/cargo-mutants")
    home = scratch.jobs_folder(tree)
    for number in range(1, jobs + 1):
        (home / f"job-{number}").mkdir(parents=True)
    env = {**env, "CARGO": str(Path(__file__).resolve().with_name("merge_gate_job_cargo.py")), TREE: str(tree),
           TMPDIR: os.environ.get("TMPDIR", ""), "TMPDIR": str(home), "GIT_CEILING_DIRECTORIES": str(home)}
    return [tool, "mutants", "--jobs", str(jobs), "--dir", str(tree), *args], env
