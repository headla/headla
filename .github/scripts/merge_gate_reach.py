"""The changed files cargo-mutants does not reach (issue #1159). It finds files by the `mod` lines it reads, so a file no such
line names gets no mutant, and the gate would pass a change of it with nothing tried."""
import re
from pathlib import Path

import merge_gate_aliases as source
import merge_gate_common as common

# `mod name;` with its attributes, on lines of its own.
MOD = re.compile(r"^[ \t]*(?P<attrs>(?:#\[[^\]]*\]\s*)*)(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(?P<name>\w+)\s*;", re.M)
TESTS_ONLY = re.compile(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]")
PLACE = re.compile(r'#\[\s*path\s*=\s*"([^"]+)"\s*\]')


def require(tree, paths, args, env):
    """Fail the gate with the name of every file that `unreached` finds."""
    left = unreached(tree, paths, args, env)
    if left:
        raise common.GateError(f"cargo-mutants does not reach {', '.join(left)}, so no function there would be tried: a "
                               "`mod` line of the source, or the build script of a registry folder, has to name the file")


def unreached(tree, paths, args, env):
    """Those of the product files `paths` that hold a function body and that cargo-mutants, with its choice `args`, does not
    reach in the scratch copy `tree`. A module that only the tests have (`#[cfg(test)]`) is left out."""
    code, said, err = common.run_apart(["cargo", "mutants", "--list-files", *args], cwd=tree, env=env)
    if code != 0:
        raise common.GateError(f"cargo mutants cannot list its files (exit {code}): {(said + err).strip()[-800:]}")
    left = sorted(set(paths) - set(said.splitlines()))
    left = [path for path in left if has_function_body(common.read_source(path))]
    tests = test_files() if left else set()
    return [path for path in left if path not in tests]


def has_function_body(text):
    code = source.code_only(text)
    return any(ends_in_body(code, match.end()) for match in re.finditer(r"\bfn\s+\w+", code))


def ends_in_body(code, at):
    """Whether the signature that goes on at `at` ends in a body, not in a `;`. What stands in its brackets, as the `;` of
    `[u8; size()]`, is not its end."""
    while match := re.compile(r"[(\[{;]").search(code, at):
        if match[0] in "{;":
            return match[0] == "{"
        at = source.closing(code, match.start())
    return False


def test_files():
    """The files of the tree that only tests have: the modules a `#[cfg(test)]` line names, and all below them."""
    listed = common.git("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.rs")
    files = {p for p in listed.split("\0") if p and Path(p).is_file()}
    modules = {path: modules_of(path, files) for path in files}
    found, new = set(), {p for named in modules.values() for p, tests_only in named if tests_only}
    while new:
        found |= new
        new = {p for path in new for p, _ in modules[path]} - found
    return found


def modules_of(path, files):
    """[(file, whether only the tests have it)] of the modules that the `mod` lines of the file `path` name."""
    text = common.read_source(path)
    here = Path(path).parent
    below = here if Path(path).name in ("mod.rs", "lib.rs", "main.rs") else here / Path(path).stem
    found = []
    for match in MOD.finditer(source.code_only(text)):
        # The place is a string, which only the text itself still holds.
        place = PLACE.search(text[slice(*match.span("attrs"))])
        name = match["name"]
        named = [here / place[1]] if place else [below / f"{name}.rs", below / name / "mod.rs"]
        found += [(p.as_posix(), bool(TESTS_ONLY.search(match["attrs"]))) for p in named if p.as_posix() in files]
    return found
