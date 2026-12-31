"""The aliases of `Result`, read as `Result` by cargo-mutants (issue #1149).

cargo-mutants knows a type by the last word of its name. For a function that returns `ApiResult<T>` it guesses bodies
such as `ApiResult::new()`, none of which compiles; for `Result<T>` it tries `Ok(())`, `Ok(true)` and so on. So the
scratch copy of a changed file names the alias `Result`: `-> ApiResult<T>` becomes `-> gate_alias_ApiResult::Result<T>`,
and a module `gate_alias_ApiResult` at the end of the file takes the alias under that name (`use super::ApiResult as Result`).
The type stays the same, no name of the file changes its meaning, and every line keeps its number (the column of a mutant
can differ from the source only in a body on the line of its return type, which rustfmt does not leave there). The tree itself
is never changed; `source_name` gives a mutant the words of the source back for the report.
A function in a module written in the file (`mod x { ... }`) keeps the alias, since the added module could not see the names of
`x`: its mutants stay unviable, and the gate names it for that (CONTRIBUTING.md, "The merge gate").
"""
import re
from pathlib import Path

import merge_gate_common as common

MODULE = "gate_alias_"
# Text the compiler does not read as code: comments, strings (raw ones too) and characters, never a lifetime.
NOT_CODE = re.compile(r"""//[^\n]*|/\*.*?\*/|\bb?r(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\(?:u\{[^}]*\}|x..|.)|[^'\\\n])'""", re.S)
# `type Name<T> = path::Result<T, E>;`, with or without its own parameters.
ALIAS = re.compile(r"(?P<pub>\bpub(?:\s*\([^)]*\))?\s+)?\btype\s+(?P<name>\w+)\s*(?:<(?P<params>[^;]*?)>)?\s*=\s*"
                   r"(?:\w+\s*::\s*|::)*(?P<of>\w+)\s*(?:<(?P<args>[^;]*)>)?\s*;")
# A module written in the file, whose names are its own, and a macro, whose text is used in other files.
OTHER_SCOPE = re.compile(r"\bmod\s+\w+\s*\{|\bmacro_rules\s*!\s*\w+\s*[({\[]")
# The words of the tree of a `use`.
USED = re.compile(r"\w+|[{},*]")
NAMED = re.compile(rf"\b{MODULE}(\w+)::Result\b")


def code_only(text):
    """`text` with a space for every character that is not code; lines and positions stay the same."""
    return NOT_CODE.sub(lambda m: re.sub(r"[^\n]", " ", m[0]), text)


def first_type(listed):
    """The first type of a parameter or argument list (a lifetime is none), without the default of a parameter."""
    types = [part.split("=")[0].split(":")[0].strip() for part in (listed or "").split(",")]
    return next((t for t in types if t and not t.startswith("'")), None)


def aliases(sources):
    """{(name, the file that alone can use it, or None for a public one)} of every alias of `Result` in `sources` ({path:
    text}), an alias of an alias too. An alias whose first parameter is not the value of the `Result` is none, and neither is
    a private one of an inline module, which the file around it cannot name."""
    found, known = [], set()
    for path, text in sources.items():
        code = code_only(text)
        own = own_scope(code)
        found += [(path, m) for m in ALIAS.finditer(code) if m["name"] != "Result" and (m["pub"] or own[m.start()] != " ")]
    while True:
        new = {(m["name"], None if m["pub"] else path) for path, m in found
               if (m["of"] == "Result" or m["of"] in usable(known, path))
               and (not first_type(m["params"]) or first_type(m["params"]) == first_type(m["args"]))} - known
        if not new:
            return known
        known |= new


def usable(known, path):
    """The names of the aliases `known` that the file `path` can use: the public ones and its own."""
    return {name for name, only in known if only in (None, path)}


def closing(code, start):
    """The position after the bracket that closes the one at `start`."""
    depth = 0
    for at in range(start, len(code)):
        depth += (code[at] in "([{") - (code[at] in ")]}")
        if depth == 0:
            return at + 1
    return len(code)


def own_scope(code):
    """`code` with a space for what stands in the brackets of every inline module and macro."""
    at = 0
    while match := OTHER_SCOPE.search(code, at):
        inside = match.end() - 1
        at = closing(code, inside)
        code = code[:inside] + re.sub(r"[^\n]", " ", code[inside:at]) + code[at:]
    return code


def return_types(code):
    """(start, end) of every return type of `code`: from its `->` to the body, the `where`, or the end of the type."""
    for arrow in re.finditer(r"->", code):
        depth = 0
        for part in re.finditer(r"->|[(\[<{;,)\]>]|\bwhere\b", code[arrow.end():]):
            word = part[0]
            if depth == 0 and word not in ("->", "(", "[", "<"):
                yield arrow.end(), arrow.end() + part.start()
                break
            depth += (word in ("(", "[", "<", "{")) - (word in (")", "]", ">"))


def imported(code):
    """The names that the `use` lines of `code` bring in, with `*` for a glob."""
    names = set()
    for use in re.finditer(r"\buse\s+([^;]*);", code):
        around, last = [], None
        for word in USED.findall(use[1] + ","):
            if word == "{":
                around.append(last)
            elif word in ",}":
                names.add(last)
                last = None
                around = around[:-1] if word == "}" else around
            elif word == "self" and around:
                last = around[-1]
            elif word != "as":
                last = word
    return names


def taken_as_result(path, code):
    """The `use` of the module at the end of the file that takes the alias `path` of the file as `Result`."""
    first = path.split("::")[0]
    if first == "self":
        return f"pub(super) use super{path[len('self'):]} as Result;"
    names = imported(code)
    if "::" not in path or first == "super" or first in names or re.search(rf"\bmod\s+{first}\b", code):
        return f"pub(super) use super::{path} as Result;"
    # The name may come from a glob, or be `crate` or another crate: the glob of the file around finds the first.
    glob = "#[allow(unused_imports)] use super::*; " if "*" in names and first != "crate" else ""
    return f"{glob}pub(super) use {path} as Result;"


def with_results(path, text, known):
    """The `text` of the file `path` with every alias `known` of its return types named `Result`; the same text when it
    has none."""
    names = sorted(usable(known, path))
    if not names:
        return text
    code = own_scope(code_only(text))
    alias = re.compile(rf"(?<![\w:])(?:[a-z_]\w*::)*(?:{'|'.join(map(re.escape, names))})\b(?!\s*::)")
    taken, out, at = {}, "", 0
    for start, end in return_types(code):
        for match in alias.finditer(code, max(start, at), end):
            module = MODULE + match[0].replace("::", "__")
            taken[module] = taken_as_result(match[0], code)
            out += f"{text[at:match.start()]}{module}::Result"
            at = match.end()
    if not taken:
        return text
    modules = [f"#[allow(non_snake_case)] mod {module} {{ {use} }}"
               for module, use in taken.items()]
    return "\n".join([(out + text[at:]).rstrip("\n"), *modules]) + "\n"


def rewritten(paths):
    """{path: text} of the files `paths` of the tree that name an alias of `Result` in a return type, as cargo-mutants
    has to read them."""
    listed = common.git("grep", "-l", "-z", "-E", "--untracked", r"\btype +[A-Za-z_]+", "--", "*.rs", ok=(0, 1))
    known = aliases({p: common.read_source(p) for p in listed.split("\0") if p and Path(p).is_file()})
    sources = {path: common.read_source(path) for path in paths}
    texts = {path: with_results(path, text, known) for path, text in sources.items()}
    return {path: text for path, text in texts.items() if text != sources[path]}


HUNK = re.compile(r"@@ -\d+(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")


def rewritten_diff(diff, texts):
    """The git diff `diff` with the new lines of the files `texts` ({path: text}) as those texts have them: cargo-mutants
    refuses a diff whose lines are not the ones of the file."""
    out, lines, number, old, new = [], None, 0, 0, 0
    for line in diff.split("\n"):
        hunk = HUNK.match(line)
        if old <= 0 and new <= 0 and hunk:
            old, number, new = int(hunk[1] or 1), int(hunk[2]), int(hunk[3] or 1)
        elif old <= 0 and new <= 0:
            if line.startswith("+++ "):
                text = texts.get(line[len("+++ b/"):].rstrip("\t"))
                lines = text.split("\n") if text else None
        elif line[:1] in ("+", " "):
            if lines:
                line = line[0] + lines[number - 1]
            number, new, old = number + 1, new - 1, old - (line[0] == " ")
        elif line[:1] == "-":
            old -= 1
        out.append(line)
    return "\n".join(out)


def source_name(what):
    """The change `what` of a mutant, or the name of a function, with every alias as the source names it."""
    return NAMED.sub(lambda m: m[1].replace("__", "::"), what)
