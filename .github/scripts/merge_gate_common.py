"""Shared helpers of the merge gate (merge_gate.py and its stages): git, cargo and the result files.

Every stage works in the repository of the current directory, so the gate runs on a planted repository in
the tests (crates/arch/tests/merge_gate_*.rs) exactly as on Headla.
"""
import json
import os
import subprocess
from pathlib import Path

# Crates whose code the browser self-test proves (it cannot run once per mutant) or that only serve tests.
NOT_GATED = ("admin/", "crates/check/", "crates/testkit/", "crates/testroot/", "bench/")


class GateError(Exception):
    """A stage could not run (a missing tool, a missing base); the gate fails with this text."""


def run_apart(args, cwd=None, env=None):
    """Run a command; (exit code, stdout, stderr). Never raises for a non-zero exit."""
    try:
        out = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, errors="replace")
    except OSError as e:
        return 127, "", f"{args[0]}: {e}"
    return out.returncode, out.stdout, out.stderr


def run(args, cwd=None, env=None):
    """Run a command; (exit code, stdout + stderr). Never raises for a non-zero exit."""
    code, out, err = run_apart(args, cwd, env)
    return code, out + err


def git(*args, ok=(0,)):
    """git's stdout, read as file content and names: a warning or trace git writes to stderr is never part of it
    (issue #725). An exit code outside `ok` fails the stage with both streams."""
    code, out, err = run_apart(["git", *args])
    if code not in ok:
        raise GateError(f"git {' '.join(args)} failed: {(out + err).strip()[-400:]}")
    return out


def root():
    return Path(git("rev-parse", "--show-toplevel").strip())


def merge_base(base):
    return git("merge-base", base, "HEAD").strip()


def untracked_files():
    """New files that are not committed yet (git-ignored ones left out): a change of the branch all the same."""
    return [p for p in git("ls-files", "--others", "--exclude-standard").splitlines() if p]


def changed_files(mb):
    """Paths added or changed between the merge base and the working tree, untracked new files included. A
    renamed file counts under its new name (`--no-renames`: rename detection would give it status R)."""
    out = git("diff", "--name-only", "--no-renames", "--diff-filter=AM", mb, "--")
    return sorted({p for p in out.splitlines() if p} | set(untracked_files()))


def is_test_path(path):
    parts = path.split("/")
    return "tests" in parts[:-1] or path.endswith("_tests.rs")


def gated_source(path):
    """A Rust source of product code: not a test, not a crate the gate leaves to the self-test."""
    return (
        path.endswith(".rs")
        and "/src/" in "/" + path
        and not is_test_path(path)
        and not path.startswith(NOT_GATED)
    )


def read_source(path):
    """The text of a source file with its line ends as they are (`read_text` would turn `\\r\\n` into `\\n`)."""
    return Path(path).read_bytes().decode(errors="replace")


# What an outer `cargo llvm-cov` run sets for its own build (its compiler wrapper is cargo-llvm-cov itself): a
# cargo run of the gate inside it must not inherit it, or every compiler call starts cargo-llvm-cov again.
OUTER_COVERAGE = ("RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "LLVM_PROFILE_FILE", "RUSTFLAGS",
                  "CARGO_ENCODED_RUSTFLAGS", "RUSTDOCFLAGS", "CARGO_ENCODED_RUSTDOCFLAGS")


def cargo_env():
    """The environment of every cargo run of the gate: the shared target directory (CARGO_TARGET_DIR, or
    `target` of the repository), without colours and without an outer coverage run's settings."""
    env = dict(os.environ)
    if any(key.startswith("CARGO_LLVM_COV") for key in env):
        env = {k: v for k, v in env.items() if not k.startswith("CARGO_LLVM_COV") and k not in OUTER_COVERAGE}
    env["CARGO_TARGET_DIR"] = os.environ.get("CARGO_TARGET_DIR") or str(root() / "target")
    env["CARGO_TERM_COLOR"] = "never"  # the gate and its tests read the logs; a workflow asks for colours (#2050)
    return env


def write_result(out_dir, stage, result):
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / f"{stage}.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


def read_result(out_dir, stage):
    path = out_dir / f"{stage}.json"
    return json.loads(path.read_text()) if path.is_file() else None
