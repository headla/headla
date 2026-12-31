"""The scratch copy of the tree the merge gate mutates (issue #566), so a stopped run never leaves a mutant behind.

`held` takes the copy for one run; `run_in` runs a tool there. The lock that guards the copy ends with the gate
process itself: its descriptor is close-on-exec and passed to no tool, so cargo-mutants, cargo, the test binaries
and any process a test starts never keep it. A gate leaves no process of its tool behind (issue #726): the tool
runs in a session of its own, which the gate stops when the tool ends or the gate is interrupted. A gate that was
killed outright cannot do that; the session it left is stopped by the finish step (`merge_gate.py stop-left`) or
by the next run before it refreshes the copy, so it cannot write into the new one.
"""
import contextlib
import fcntl
import hashlib
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import merge_gate_common as common
import merge_gate_session as session

# The lock file's holder: its process id padded to this width and a newline, written in one write over the
# start of the file, so a reader never sees an empty file or a mix of two ids.
WIDTH = 20
# Run by `sh` before the tool: the record names the session (the shell's id, which `exec` keeps for the tool)
# before the tool starts, so a gate killed at any moment leaves a record of what it started.
RECORD_THEN_TOOL = 'echo "$$" > "$0.new" && mv "$0.new" "$0" && exec "$@"'


def scratch_tree():
    """The folder of the scratch copy: in the target directory, so it is the user's own and git ignores it, and
    one per repository, so two checkouts that share the target directory never meet there; the same path on
    every run, so its builds replace those of the run before."""
    key = hashlib.sha256(str(common.root()).encode()).hexdigest()[:12]
    return Path(common.cargo_env()["CARGO_TARGET_DIR"]).resolve() / f"merge-gate-tree-{key}"


def jobs_folder(tree):
    """The folder of the copies of the scratch copy `tree` that a run with several jobs makes (issue #1063)."""
    return Path(f"{tree}.jobs")


@contextlib.contextmanager
def held(tree, texts=None):
    """Hold the scratch copy `tree` for this run, with the copy brought up to date with the tree, except that the
    files `texts` ({path: text}) hold that text there (merge_gate_aliases.py, merge_gate_registries.py). The lock file
    `<tree>.lock` names the holder's process id; a second run while the holder lives fails with it and leaves
    the copy alone, since the holder's tools work in it. A tool left from a killed run is stopped first. The
    copy stays after the run, so the next run's build reuses what did not change; the jobs' copies of it do not."""
    tree.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(f"{tree}.lock", os.O_RDWR | os.O_CREAT | os.O_CLOEXEC, 0o600)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        holder = os.pread(fd, 64, 0).decode(errors="replace").split("\n")[0].strip() or "unknown"
        os.close(fd)
        raise common.GateError(f"another merge gate run (process {holder}) works on this checkout: wait "
                               "for it to end, then run the gate again") from None
    except BaseException:
        os.close(fd)
        raise
    try:
        os.pwrite(fd, f"{os.getpid():<{WIDTH}}\n".encode(), 0)
        stop_left_tool(tree)
        copy_tree(tree, texts or {})
        try:
            yield tree
        finally:
            shutil.rmtree(jobs_folder(tree), ignore_errors=True)
    finally:
        os.close(fd)


def run_in(tree, args, env):
    """Run `args` in the copy `tree`, in a session of its own whose id `<tree>.pid` records from before the tool
    starts; (exit code, stdout + stderr). When the tool ends, or the gate is interrupted (Ctrl-C, SIGTERM,
    SIGHUP), every process left in the session is stopped before this returns or raises."""
    record = Path(f"{tree}.pid")
    record.unlink(missing_ok=True)
    # The output goes to a file, not a pipe: a process the tool leaves running keeps a pipe open, and the gate
    # would wait for it.
    with tempfile.TemporaryFile() as output:
        try:
            tool = subprocess.Popen(["sh", "-c", RECORD_THEN_TOOL, str(record), *args], cwd=tree, env=env,
                                    stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
        except OSError as e:
            return 127, f"{args[0]}: {e}"
        try:
            with session.signals_end_run():
                tool.wait()
        finally:
            session.stop(tool.pid, tool)
            tool.wait()
            record.unlink(missing_ok=True)
        output.seek(0)
        return tool.returncode, output.read().decode(errors="replace")


def stop_left_tool(tree):
    """Stop the session of a tool that a killed run left working in `tree` (named in `<tree>.pid`), so it
    cannot write into the next copy, and wait until none of it is left. Only a session one of whose processes
    works on the copy is stopped: a process id used again by another program is left alone. The jobs' copies that
    run left go too: they can fill the disk."""
    record = Path(f"{tree}.pid")
    text = record.read_text().strip() if record.is_file() else ""
    if text.isdigit() and any(session.works_in(pid, tree) for pid in session.members(int(text))):
        left = session.stop(int(text))
        if left:
            raise common.GateError(f"processes {left} of an earlier merge gate run do not stop: stop them, "
                                   "then run the gate again")
    record.unlink(missing_ok=True)
    remove_tree(jobs_folder(tree))


def copy_tree(to, texts):
    """Bring the copy `to` up to date with every file of the tree (tracked ones and new ones git does not
    ignore; deleted ones left out). A file whose copy has the same bytes and mode is left as it is, with its
    time, so cargo reuses its build; any other copy is written anew and gets a new time, so cargo never takes
    an older build (maybe of a mutant a killed run left in the copy) for it. The files `texts` get that text instead
    of their own, by the same rule."""
    if to.is_symlink() or to.is_file():
        to.unlink()
    listed = common.git("ls-files", "-z", "--cached", "--others", "--exclude-standard")
    wanted = {p for p in listed.split("\0") if p and (Path(p).is_file() or Path(p).is_symlink())}
    prune(to, wanted)
    for path in sorted(wanted):
        if path in texts:
            refresh_text(texts[path], to / path)
        else:
            refresh(Path(path), to / path)


def prune(to, wanted):
    """Remove from the copy `to` every file and link that is not a `wanted` path, and folders left empty."""
    for folder, dirs, files in os.walk(to, topdown=False):
        base = Path(folder)
        for name in [*files, *(d for d in dirs if (base / d).is_symlink())]:
            if str((base / name).relative_to(to)) not in wanted:
                (base / name).unlink()
        if base != to and not any(base.iterdir()):
            base.rmdir()


def refresh(source, copy):
    """Make `copy` the same as `source` (a file or a link), writing it only when it differs."""
    if source.is_symlink():
        if copy.is_symlink() and os.readlink(copy) == os.readlink(source):
            return
    elif same_file(source, copy):
        return
    remove_tree(copy)
    copy.parent.mkdir(parents=True, exist_ok=True)
    if source.is_symlink():
        copy.symlink_to(os.readlink(source))
    else:
        shutil.copyfile(source, copy)
        shutil.copymode(source, copy)


def refresh_text(text, copy):
    """Make `copy` a file that holds `text`, writing it only when it differs."""
    if copy.is_symlink() or not copy.is_file() or copy.read_bytes() != text.encode():
        remove_tree(copy)
        copy.parent.mkdir(parents=True, exist_ok=True)
        copy.write_bytes(text.encode())


def same_file(source, copy):
    """Whether the regular file `copy` has the bytes and permissions of `source`."""
    if copy.is_symlink() or not copy.is_file():
        return False
    if source.stat().st_mode != copy.stat().st_mode or source.stat().st_size != copy.stat().st_size:
        return False
    return source.read_bytes() == copy.read_bytes()


def remove_tree(path):
    """Remove `path` (a file, a link or a folder), if it is there."""
    if path.is_symlink() or path.is_file():
        path.unlink()
    elif path.exists():
        shutil.rmtree(path)
