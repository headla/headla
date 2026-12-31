"""The process session of a tool the merge gate runs (issue #726): every process the tool starts, also in a
process group of its own (cargo-mutants puts each test run into one), stays in the tool's session unless it
starts a session itself. Stopping the session stops them all; `stop` waits until none is left.

There is no system call that signals a whole session, so the members are listed with `pgrep -s` and killed
one by one until the list is empty. A zombie is no longer a member: it runs nothing.
"""
import contextlib
import os
import signal
import time
from pathlib import Path

import merge_gate_common as common

# How long `stop` waits for the last member to go.
PATIENCE = 10


def members(sid):
    """The process ids of the session `sid` that still run (zombies left out)."""
    if sid <= 0:
        return []
    code, said = common.run(["pgrep", "-s", str(sid)])
    listed = [p for p in said.split() if p.isdigit()] if code == 0 else []
    if not listed:
        return []
    code, said = common.run(["ps", "-o", "pid=,stat=", "-p", ",".join(listed)])
    rows = (line.split() for line in said.splitlines())
    return [int(row[0]) for row in rows if len(row) >= 2 and row[0].isdigit() and not row[1].startswith("Z")]


def stop(sid, leader=None):
    """Kill every member of the session `sid` and wait (at most PATIENCE s) until none is left; the members
    still running at the end (empty when all are gone). `leader`, the Popen of the session's first process
    when it is this process's child, is reaped on the way."""
    deadline = time.monotonic() + PATIENCE
    while True:
        left = members(sid)
        for pid in left:
            with contextlib.suppress(ProcessLookupError, PermissionError):
                os.kill(pid, signal.SIGKILL)
        if leader is not None:
            with contextlib.suppress(OSError):
                leader.poll()
        if not left or time.monotonic() > deadline:
            return left
        time.sleep(0.05)


def works_in(pid, tree):
    """Whether the process `pid` works on the copy `tree`: its command line names it (cargo-mutants' `--dir`)
    or its working directory lies in it or in a job's copy of it (`<tree>.jobs`; cargo and the tests; readable
    where /proc is, as on the build machine). A process id used again by another program does neither."""
    code, said = common.run(["ps", "-o", "args=", "-p", str(pid)])
    if code == 0 and str(tree) in said:
        return True
    with contextlib.suppress(OSError):
        cwd = Path(os.readlink(f"/proc/{pid}/cwd"))
        return any(place in (cwd, *cwd.parents) for place in (tree, Path(f"{tree}.jobs")))
    return False


@contextlib.contextmanager
def signals_end_run():
    """While inside, SIGTERM and SIGHUP (a closed connection) end the gate as Ctrl-C does, by an exception, so
    the code that stops the tool's session runs; the handlers before are restored after."""
    def end(signum, _frame):
        raise SystemExit(128 + signum)

    before = {s: signal.signal(s, end) for s in (signal.SIGTERM, signal.SIGHUP)}
    try:
        yield
    finally:
        for s, handler in before.items():
            signal.signal(s, handler)
