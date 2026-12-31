//! The standards documents are checked, not trusted: every code path, document, test and self-test step named in `docs/asvs.md` and
//! `docs/standards.md` must exist, and a requirement is only "met" when it names code and a test (or a self-test step). A gap of
//! level 1 or 2 must name its issue, and "not applicable" says why. A gap never names an issue that is done (`repaired.rs`).

mod docs_common;
#[path = "standards_docs/has_test.rs"]
mod has_test;
#[path = "standards_docs/repaired.rs"]
mod repaired;
#[path = "standards_docs/summary.rs"]
mod summary;

use docs_common::{read, root, rs_files};
use has_test::has_test;
use std::fs;
use std::path::Path;

/// Every Rust source of the workspace and the admin, as one text.
fn sources() -> String {
    fn walk(dir: &Path, out: &mut String) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() {
                if name != "target" && name != ".git" {
                    walk(&path, out);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push_str(&fs::read_to_string(&path).unwrap_or_default());
                out.push('\n');
            }
        }
    }
    let mut all = String::new();
    for base in ["crates", "admin"] {
        walk(&root().join(base), &mut all);
    }
    all
}

/// The steps of the self-test: each file of `crates/check/src/steps` registers the steps it defines as
/// `StepInfo { name: "…", … }`, `StepInfo::new("…", …)` or `StepInfo::local("…", …)` (issue #530) in its `STEPS` list, or as
/// `auto_step!("…", …)` (issue #295). A `*_tests.rs` file declares no step.
fn steps() -> Vec<String> {
    let mut files = vec![];
    rs_files(&root().join("crates/check/src/steps"), &mut files);
    let mut names = vec![];
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_default();
        if text.contains("#[cfg(test)]\n#[path = \"steps_tests.rs\"]")
            || file.to_string_lossy().ends_with("_tests.rs")
        {
            continue;
        }
        for part in text.split("StepInfo {").skip(1) {
            let name = part
                .split("name: \"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .filter(|_| part.trim_start().starts_with("name:"));
            if let Some(name) = name {
                names.push(name.to_string());
            }
        }
        names.extend(made_steps(&text));
        names.extend(auto_steps(&text));
    }
    names
}

/// The names of the steps a file declares with `StepInfo::new("name", …)` or `StepInfo::local("name", …)`.
fn made_steps(text: &str) -> Vec<String> {
    ["StepInfo::new(\"", "StepInfo::local(\""]
        .iter()
        .flat_map(|call| text.split(call).skip(1))
        .filter_map(|part| part.split('"').next().map(String::from))
        .collect()
}

/// The names of the steps a file declares with `auto_step!("name", …)` or `auto_step!(local "name", …)`.
fn auto_steps(text: &str) -> Vec<String> {
    text.split("auto_step!(")
        .skip(1)
        .filter_map(|part| {
            let part = part.trim_start();
            let part = part.strip_prefix("local ").unwrap_or(part);
            part.strip_prefix('"')?.split('"').next().map(String::from)
        })
        .collect()
}

/// The backticked words of a text.
fn ticks(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

fn is_path(token: &str) -> bool {
    token.contains('/')
        || [".md", ".rs", ".html", ".sql"]
            .iter()
            .any(|e| token.ends_with(e))
}

/// What is wrong with one backticked word of an evidence cell, if anything.
fn check_token(token: &str, sources: &str, steps: &[String]) -> Option<String> {
    if let Some(step) = token.strip_prefix("step:") {
        return (!steps.iter().any(|s| s == step)).then(|| format!("no self-test step {step}"));
    }
    if is_path(token) {
        return (!root().join(token).exists()).then(|| format!("no file {token}"));
    }
    (!has_test(sources, token)).then(|| format!("no test named {token}"))
}

/// The rows of the requirement tables: (id, level, status, evidence).
fn rows(asvs: &str) -> Vec<(String, u8, String, String)> {
    asvs.lines()
        .filter(|l| l.starts_with("| V"))
        .filter_map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            let level = cells.get(2)?.parse().ok()?;
            // A requirement id such as V6.2.1; the summary rows ("V6 Authentication") are skipped.
            cells.get(1).filter(|id| id.matches('.').count() == 2)?;
            Some((
                cells.get(1)?.to_string(),
                level,
                cells.get(4)?.to_string(),
                cells.get(5)?.to_string(),
            ))
        })
        .collect()
}

/// The problems of one row.
fn row_problems(
    id: &str,
    level: u8,
    status: &str,
    evidence: &str,
    sources: &str,
    steps: &[String],
) -> Vec<String> {
    let words = ticks(evidence);
    let wrong = words.iter().filter_map(|t| check_token(t, sources, steps));
    let mut out: Vec<String> = wrong.map(|p| format!("{id}: {p}")).collect();
    let code = words.iter().any(|t| is_path(t));
    let proof = words.iter().any(|t| !is_path(t));
    match status {
        "met" if !(code && proof) => {
            out.push(format!("{id}: met needs a code path and a test or step"))
        }
        "partly met" | "not met" if level <= 2 && !evidence.contains("issue: #") => {
            out.push(format!("{id}: a gap of level {level} needs an issue"))
        }
        "not applicable" if !evidence.contains("note: ") => {
            out.push(format!("{id}: not applicable needs a note that says why"))
        }
        "met" | "partly met" | "not met" | "not applicable" => {}
        other => out.push(format!("{id}: unknown status \"{other}\"")),
    }
    out
}

#[test]
fn every_asvs_row_names_real_evidence_and_met_means_code_and_test() {
    let asvs = read("docs/asvs.md");
    let all = rows(&asvs);
    assert!(
        all.len() >= 180,
        "only {} rows read from docs/asvs.md",
        all.len()
    );
    let (sources, steps) = (sources(), steps());
    let mut problems = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for (id, level, status, evidence) in &all {
        if !seen.insert(id.clone()) {
            problems.push(format!("{id}: listed twice"));
        }
        problems.extend(row_problems(id, *level, status, evidence, &sources, &steps));
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn the_standards_register_points_at_real_files_and_tests() {
    let text = read("docs/standards.md");
    let (sources, steps) = (sources(), steps());
    let problems: Vec<String> = ticks(&text)
        .into_iter()
        .filter(|t| is_path(t) || t.starts_with("test:") || t.starts_with("step:"))
        .filter(|t| {
            !t.contains(' ') && !t.contains('*') && !t.contains('{') && !t.starts_with("http")
        })
        .filter_map(|t| {
            let token = t.strip_prefix("test:").unwrap_or(t);
            check_token(token, &sources, &steps)
        })
        .collect();
    assert!(!text.is_empty(), "docs/standards.md is missing");
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

/// The pages of `docs/security/` are checked the same way: every test, step and file they name in
/// backticks must exist.
#[test]
fn the_security_documents_point_at_real_files_and_tests() {
    let dir = root().join("docs/security");
    let mut pages: Vec<String> = fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".md"))
                .collect()
        })
        .unwrap_or_default();
    pages.sort();
    assert!(pages.len() >= 4, "the security documents: {pages:?}");
    let (sources, steps) = (sources(), steps());
    let mut problems = vec![];
    for page in &pages {
        let text = read(&format!("docs/security/{page}"));
        for t in ticks(&text) {
            let named = is_path(t) || t.starts_with("test:") || t.starts_with("step:");
            let plain =
                !t.contains(' ') && !t.contains('*') && !t.contains('{') && !t.starts_with("http");
            // A path from the root is a file of the operator's server (`/etc/headla`): a path of the repository has no slash in front.
            if !(named && plain) || t.starts_with("/etc/") || t.starts_with("/var/") {
                continue;
            }
            // A path in these pages is relative to the repository, or to `docs/security/` for a sibling page.
            let token = t.strip_prefix("test:").unwrap_or(t);
            let sibling = !token.contains('/') && token.ends_with(".md");
            let found = if sibling {
                root().join("docs/security").join(token).exists()
            } else {
                check_token(token, &sources, &steps).is_none()
            };
            if !found {
                problems.push(format!("docs/security/{page}: {t} does not exist"));
            }
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
