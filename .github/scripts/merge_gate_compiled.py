"""The mutants whose own crate was not compiled (issue #1233): they are no result.

Cargo decides from file times and its record of a crate whether it compiles the crate again. When that record names the files of
another folder, cargo does not see the mutated file: the tests run on the unchanged code, and what they say is about that
code. The log of a mutant tells: its build says `Compiling <crate>` for a crate that cargo compiled, and `Fresh <crate>` for
one it took as it was.
"""
import re
from pathlib import Path

import merge_gate_unproven as unproven

# What cargo-mutants writes into a log after each cargo run; the first run is the build of the mutant. What the tests print
# comes later, and a test that runs cargo itself can print any crate there.
END_OF_RUN = "\n*** result:"
# The colours cargo writes when it is told to (`CARGO_TERM_COLOR: always` in the workflows, issue #2050).
COLOUR = re.compile(r"\x1b\[[0-9;]*m")


def compiled(log, package):
    """Whether the build in the text `log` of a mutant compiled the crate `package`."""
    build = COLOUR.sub("", log.split(END_OF_RUN)[0])
    return re.search(rf"^ *Compiling {re.escape(package)} v", build, re.M) is not None


def not_compiled(mutants_out):
    """{the name of a mutant as the result files give it: why it is no result} of the run in `mutants_out`. A mutant without
    its log is one of them: nothing says that it was compiled."""
    found = {}
    for mutant, _, log in unproven.tested(mutants_out):
        package, path = mutant.get("package", ""), Path(mutants_out) / (log or "")
        text = path.read_text(errors="replace") if path.is_file() else ""
        if not compiled(text, package):
            found[mutant.get("name")] = f"no `Compiling {package}` in the build of its log {log}"
    return found
