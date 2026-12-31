//! Read the source tree as text. Shared by the architecture rules of this crate and, through a
//! `#[path]` include, by the source rules of `headla-core`'s tests (the ASVS and admin rules).

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

/// The root of the tree under test, found when the test runs: Cargo sets `CARGO_MANIFEST_DIR` for it. The folder fixed when the test
/// was built is only the fallback, because checkouts that share one target folder build a test to the same file, and a test built from
/// another checkout would read that checkout's files (issue #344).
pub fn root() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What starts the name of a module the merge gate adds to a changed file of its scratch copy (issue #1149).
const GATE_ALIAS: &str = "gate_alias_";

/// What starts the line of `mod` lines the merge gate adds to a registry file of its scratch copy (issue #1159).
const GATE_MODULES: &str = "#[cfg(any())] #[path = ";

/// The text of a file as its author wrote it. In its scratch copy the merge gate names an alias of `Result` in a changed
/// file `gate_alias_<alias>::Result` and adds a module for it at the end (`.github/scripts/merge_gate_aliases.py`), so
/// cargo-mutants reads the type, and it shows the modules of a registry folder in one line of their own
/// (`.github/scripts/merge_gate_registries.py`). The rules of this crate judge the source, not that change; any other text
/// stays as it is.
pub fn as_written(text: &str) -> String {
    let added = format!("#[allow(non_snake_case)] mod {GATE_ALIAS}");
    let own: String = text
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(GATE_MODULES))
        .collect();
    let mut parts = own
        .split(&added)
        .next()
        .unwrap_or_default()
        .split(GATE_ALIAS);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        match part.split_once("::Result") {
            Some((name, rest)) if name.chars().all(|c| c.is_alphanumeric() || c == '_') => {
                out += &name.replace("__", "::");
                out += rest;
            }
            _ => {
                out += GATE_ALIAS;
                out += part;
            }
        }
    }
    out
}

/// Every file under `dir` with one of the extensions: (path relative to the root, text).
pub fn files(dir: &str, extensions: &[&str]) -> Vec<(String, String)> {
    fn walk(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n == "target" || n == "node_modules")
                {
                    continue;
                }
                walk(&path, extensions, out);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
            {
                out.push(path);
            }
        }
    }
    let base = root();
    let mut found = vec![];
    walk(&base.join(dir), extensions, &mut found);
    found
        .into_iter()
        .filter_map(|p| {
            let text = as_written(&fs::read_to_string(&p).ok()?);
            let rel = p.strip_prefix(&base).ok()?.display().to_string();
            Some((rel, text))
        })
        .collect()
}

pub fn admin_sources() -> Vec<(String, String)> {
    files("admin/src", &["rs"])
        .into_iter()
        .filter(|(p, _)| !p.ends_with("_tests.rs") && !p.contains("/tests"))
        .collect()
}

pub fn with(sources: &[(String, String)], needle: &str) -> Vec<String> {
    sources
        .iter()
        .filter(|(_, t)| t.contains(needle))
        .map(|(p, _)| p.clone())
        .collect()
}

/// Every Rust file of the workspace: all crates and the admin (path relative to the root, text).
pub fn rust_sources() -> Vec<(String, String)> {
    let mut all = files("crates", &["rs"]);
    all.extend(files("admin", &["rs"]));
    all
}

/// The `Cargo.toml` of every crate and of the admin: `crates/<name>/Cargo.toml`, `admin/Cargo.toml`.
pub fn manifests() -> Vec<(String, String)> {
    let mut all = files("crates", &["toml"]);
    all.extend(files("admin", &["toml"]));
    all.into_iter()
        .filter(|(p, _)| p.ends_with("/Cargo.toml") && p.matches('/').count() <= 2)
        .collect()
}

/// The files of the repository: the ones git tracks (what `git grep` searches), else every file below the root, without `.git`,
/// `target`, `shots`, `node_modules` and `*.noindex` folders. The ones git lists are relative to the root; `shots/` is never listed.
pub fn tracked_paths() -> Vec<PathBuf> {
    let listed = std::process::Command::new("git")
        .arg("-C")
        .arg(root())
        .args(["ls-files", "-z"])
        .output()
        .ok()
        .filter(|o| o.status.success());
    match listed {
        Some(out) => String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|p| !p.is_empty() && !p.starts_with("shots/"))
            .map(|p| root().join(p))
            .collect(),
        None => {
            let mut all = vec![];
            collect_all(&root(), &mut all);
            all
        }
    }
}

fn collect_all(dir: &Path, all: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !path.is_dir() {
            all.push(path);
        } else if ![".git", "target", "shots", "node_modules"].contains(&name.as_str())
            && !name.ends_with(".noindex")
        {
            collect_all(&path, all);
        }
    }
}

/// Every tracked file as (path relative to the root, text); a file that is not text (UTF-8) is left out.
pub fn tracked() -> Vec<(String, String)> {
    tracked_paths()
        .into_iter()
        .filter_map(|p| {
            let text = as_written(&fs::read_to_string(&p).ok()?);
            let rel = p.strip_prefix(root()).ok()?.display().to_string();
            Some((rel, text))
        })
        .collect()
}
