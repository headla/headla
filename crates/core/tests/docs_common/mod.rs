//! Helpers shared by the tests that hold the documents to the code (issue #533): the root of the repository, a file read
//! from it, and the Rust files under a folder.

use std::fs;
use std::path::{Path, PathBuf};

/// Found when the test runs, not when it was built (a shared target folder may hold a build from another checkout).
pub fn root() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The text of the file at `relative` to the root, or nothing when it cannot be read.
pub fn read(relative: &str) -> String {
    fs::read_to_string(root().join(relative)).unwrap_or_default()
}

/// Every `.rs` file under `dir`, folders included (a list of folders still to read, not a recursion).
pub fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
}

/// The text of a page between the heading `start` and the next heading of the same level or higher.
#[allow(dead_code)] // not every test file that shares this module reads a page by heading
pub fn section_of(page: &str, start: &str) -> String {
    let doc = read(page);
    let level = start.split(' ').next().unwrap_or_default().len();
    let after = doc.split(start).nth(1).unwrap_or_default();
    let end = after
        .lines()
        .skip(1)
        .position(|l| {
            let hashes = l.chars().take_while(|c| *c == '#').count();
            hashes > 0 && hashes <= level && l.chars().nth(hashes) == Some(' ')
        })
        .map(|n| n + 1)
        .unwrap_or(usize::MAX);
    after.lines().take(end).collect::<Vec<_>>().join("\n")
}

/// One line of prose: line breaks and runs of spaces become one space, so a wrapped sentence is found.
#[allow(dead_code)] // as above
pub fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
