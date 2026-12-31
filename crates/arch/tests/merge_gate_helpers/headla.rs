//! Headla itself as a repository of a test: a copy of its tree, and the gate's scratch copy of that copy (used by
//! `merge_gate_on_headla.rs` and `merge_gate_error_value.rs`).

use super::{commit, copy_tracked, product_files, read, run, scratch, tools, write, Scratch};
use headla_arch::source_scan::{as_written, root};
use std::path::{Path, PathBuf};

/// A repository in its own folder holding the files of Headla's tree that git tracks (or every file outside
/// builds where the tree is the gate's scratch copy without git) on `main`, with a branch `change` checked out;
/// `name` keeps the folders of tests that run at once apart. Untracked local files stay out (issue #959).
pub fn headla_copy(name: &str) -> Scratch {
    headla_copy_in(scratch(&format!("headla-copy-{name}")))
}

/// [`headla_copy`] in the folder `dir`, with the product files as their author wrote them: where the tree is the gate's
/// scratch copy, they hold what the gate wrote for cargo-mutants (issue #1159).
pub fn headla_copy_in(dir: Scratch) -> Scratch {
    copy_tracked(&root(), &dir);
    for path in product_files(&dir) {
        write(&dir, &[(&path, &as_written(&read(&dir, &path)))]);
    }
    assert_eq!(run(&dir, "git", &["init", "-q", "-b", "main"], &[]).0, 0);
    commit(&dir, &[], "chore: start");
    assert_eq!(
        run(&dir, "git", &["checkout", "-q", "-b", "change"], &[]).0,
        0
    );
    dir
}

/// Bring the gate's scratch copy of the current repository up to date, as for a change of every product file, and print its
/// folder and the files cargo-mutants does not reach there.
const COPY: &str = "import sys
sys.path.insert(0, sys.argv[1])
import merge_gate_aliases as aliases, merge_gate_common as common, merge_gate_reach as reach
import merge_gate_registries as registries, merge_gate_scratch as scratch
files = [p for p in common.git('ls-files').splitlines() if common.gated_source(p)]
with scratch.held(scratch.scratch_tree(), registries.with_modules(aliases.rewritten(files))) as tree:
    print(tree)
    print('UNREACHED', reach.unreached(tree, files, [], common.cargo_env()))
";

/// The gate's scratch copy of the Headla copy `dir`, made by [`COPY`].
pub fn shown(dir: &Path) -> PathBuf {
    tools();
    let target = dir.join("target");
    let scripts = root().join(".github/scripts").display().to_string();
    let env = [("CARGO_TARGET_DIR", target.as_path())];
    let (code, said) = run(dir, "python3", &["-I", "-B", "-c", COPY, &scripts], &env);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("UNREACHED []"), "{said}");
    PathBuf::from(said.lines().next().unwrap_or_default())
}
