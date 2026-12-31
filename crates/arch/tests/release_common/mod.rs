//! Helpers shared by the tests of a release (issues #7 and #501): read a file of the repository, split a workflow into its jobs, and
//! run the pin check in a planted tree.

#![allow(dead_code)]

use headla_arch::source_scan::root;
use std::fs;
use std::path::Path;
use std::process::Command;

/// A file of the repository, or nothing when it is missing.
pub fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The release workflow. Not every test file that holds these helpers reads it.
#[allow(dead_code)]
pub fn workflow() -> String {
    read(".github/workflows/release.yml")
}

/// The jobs of a workflow: (name, text), each from its `  name:` line to the next.
pub fn jobs(text: &str) -> Vec<(String, String)> {
    let body = text.split("\njobs:\n").nth(1).unwrap_or("");
    let mut out: Vec<(String, String)> = vec![];
    for line in body.lines() {
        let job = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
        match job {
            Some(name) if !name.starts_with(' ') && !name.starts_with('#') => {
                out.push((name.to_string(), String::new()))
            }
            _ => {
                if let Some((_, t)) = out.last_mut() {
                    t.push_str(line);
                    t.push('\n');
                }
            }
        }
    }
    out
}

/// Runs `check-pins.sh` in the planted tree `dir`, which holds a copy of it, and takes the tree away: what it said.
pub fn pins_of(dir: &Path) -> String {
    let out = Command::new("sh")
        .arg(".github/scripts/check-pins.sh")
        .current_dir(dir)
        .output();
    let _ = fs::remove_dir_all(dir);
    let out = out.unwrap_or_else(|e| panic!("sh is needed: {e}"));
    String::from_utf8_lossy(&out.stdout).into_owned()
}
