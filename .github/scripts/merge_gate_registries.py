"""The modules of the registry folders, shown to cargo-mutants (issue #1159).

The build script writes the `mod` lines of such a folder (crates/registry-build), and the source only has
`include!(concat!(env!("OUT_DIR"), "/<name>.rs"))`. cargo-mutants finds files by the `mod` lines it reads in the source, so it
would make no mutant in the folder. In the scratch copy a file with such an include gets the `mod` lines of its
folder as one more line at its end. They are switched off (`#[cfg(any())]`): cargo-mutants reads them all the same, and the
compiler still takes the modules from the generated file, which also holds the list of the entries. The other lines keep
their number, so the diff of the change still fits, and the tree itself is never changed. The architecture rules leave the line
out when they read the copy (`as_written` in crates/arch/src/source_scan.rs knows its start).
A registry this file does not understand is not silent: merge_gate_reach.py names its changed files.
"""
import os
import re
from pathlib import Path

import merge_gate_common as common

INCLUDE = re.compile(r'^[ \t]*include!\s*\(\s*concat!\s*\(\s*env!\s*\(\s*"OUT_DIR"\s*\)\s*,\s*"/(\w+)\.rs"\s*\)\s*\)\s*;', re.M)


def with_modules(texts):
    """{path: text} of the files the scratch copy holds with another text than the tree: `texts`, and every file of product
    code that includes the generated list of a registry folder, with the `mod` lines of that folder."""
    listed = common.git("grep", "-l", "-z", "-F", "--untracked", "-e", "include!(", "--", "*.rs", ok=(0, 1))
    changed = dict(texts)
    for path in (p for p in listed.split("\0") if p and common.gated_source(p) and Path(p).is_file()):
        text = texts[path] if path in texts else common.read_source(path)
        lines = [mod_line(path, folder) for folder in folders(path, text)]
        lines = [line for line in lines if line not in text]
        if lines:
            changed[path] = "\n".join([text.rstrip("\n"), *lines]) + "\n"
    return changed


def folders(path, text):
    """The registry folders whose generated list the file `path` with the text `text` includes: the build script of its
    crate names the list and, next to it, the folder (`name: "sinks", dir: "src/…/sinks"`)."""
    crate = next((p for p in Path(path).parents if (p / "Cargo.toml").is_file()), None)
    if crate is None or not (crate / "build.rs").is_file():
        return []
    build = common.read_source(crate / "build.rs")
    found = [re.search(rf'"{name}"\s*,\s*(?:dir\s*:\s*)?"([^"]+)"', build) for name in INCLUDE.findall(text)]
    return [crate / match[1] for match in found if match and (crate / match[1]).is_dir()]


def entries(folder):
    """The files of the modules of a registry folder, by the rule of `entries_of` in crates/registry-build/src/lib.rs."""
    files = [p for p in folder.glob("*.rs") if p.stem != "mod" and not p.stem.endswith("_tests")]
    return sorted([*files, *folder.glob("*/mod.rs")])


def mod_line(path, folder):
    """The `mod` lines of the entries of `folder` as one line of the file `path`."""
    mods = []
    for entry in entries(folder):
        name = entry.parent.name if entry.name == "mod.rs" else entry.stem
        place = os.path.relpath(entry, Path(path).parent)
        mods.append(f'#[cfg(any())] #[path = "{place}"] mod {name};')
    return " ".join(mods)
