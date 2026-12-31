//! Issues built at the same time must merge (issue #295). Adding a self-test step or a change log entry is adding a file: no `mod.rs`, list,
//! `plan.rs`, `runner.rs`, test or line of `CHANGELOG.md` is edited. This holds the tree to that (the domain folders of the steps have no list; `plan.rs`
//! and `runner.rs` name no step that is not in the baseline; the files of `changelog.d` are as they should be). The case itself, two branches that
//! merge, is `parallel_merges.rs`.

mod python_common;

use headla_arch::baseline;
use headla_arch::source_scan::{files, root};
use python_common::python;

/// The `module::function(` names that a line with `.await` calls, such as `unsaved::unsaved_changes(`.
fn calls(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines().filter(|l| l.contains(".await")) {
        let bytes: Vec<char> = line.chars().collect();
        let mut at = 0;
        while let Some(found) = line[at..].find("::") {
            let end = at + found;
            let before: String = line[..end]
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let after: String = line[end + 2..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let open = line[end + 2 + after.len()..].starts_with('(');
            if open && !before.is_empty() && !after.is_empty() {
                out.push(format!(
                    "{}::{after}",
                    before.chars().rev().collect::<String>()
                ));
            }
            at = end + 2;
            if at >= bytes.len() {
                break;
            }
        }
    }
    out
}

/// The names of the modules below `steps/<domain>/`: a call of `module::function` with one of them names a step.
fn step_modules() -> Vec<String> {
    let mut names = vec![];
    for (path, _) in files("crates/check/src/steps", &["rs"]) {
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() >= 6 {
            let leaf = parts[5].trim_end_matches(".rs");
            if parts.len() == 6 && leaf != "mod" && !leaf.ends_with("_tests") {
                names.push(leaf.to_string());
            } else if parts.len() == 7 && parts[6] == "mod.rs" {
                names.push(parts[5].to_string());
            }
        }
    }
    names
}

#[test]
fn a_call_that_names_a_step_is_found_and_the_registry_call_is_allowed() {
    let text = "        unsaved::unsaved_changes(&admin, t, r).await;\n        crate::steps::run_autos(Some(&admin), t, base, r).await;\n        let x = 1;\n";
    assert_eq!(
        calls(text),
        ["unsaved::unsaved_changes", "steps::run_autos"]
    );
}

#[test]
fn plan_and_runner_name_no_step_that_is_not_in_the_baseline() {
    let mut found = vec![];
    let steps = step_modules();
    for (path, text) in files("crates/check/src", &["rs"]) {
        if path.ends_with("/plan.rs") || path.ends_with("/runner.rs") {
            let file = path.rsplit('/').next().unwrap_or("");
            for call in calls(&text)
                .into_iter()
                .filter(|c| steps.iter().any(|m| c.starts_with(&format!("{m}::"))))
            {
                found.push(format!("{file}: {call}"));
            }
        }
    }
    if let Err(e) = baseline::verify("step_calls", &found) {
        panic!("a step that `plan.rs` or `runner.rs` calls is a line that two branches both add: write the step with `auto_step!` in its own file instead (see CONTRIBUTING.md).\n{e}");
    }
}

#[test]
fn the_domain_folders_of_the_steps_have_no_list_of_modules_or_of_steps() {
    let mut found = vec![];
    for (path, text) in files("crates/check/src/steps", &["rs"]) {
        let parts: Vec<&str> = path.split('/').collect();
        let is_domain_mod = parts.len() == 6 && parts[5] == "mod.rs";
        let is_top_mod = parts.len() == 5 && parts[4] == "mod.rs";
        if !is_domain_mod && !is_top_mod {
            continue;
        }
        for line in text.lines().map(str::trim) {
            let module = (line.starts_with("pub mod ") || line.starts_with("mod "))
                && line.ends_with(';')
                && !line.contains("tests")
                && line != "mod auto;";
            if module || (is_domain_mod && line.contains("::STEPS,")) {
                found.push(format!("{path}: {line}"));
            }
        }
        let name = if is_domain_mod {
            format!("steps_{}.rs", parts[4])
        } else {
            "steps_domains.rs".to_string()
        };
        if !text.contains(&name) {
            found.push(format!("{path}: it does not include {name}"));
        }
    }
    assert!(
        found.is_empty(),
        "the modules and the lists of steps are written by the build:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_files_of_the_changelog_folder_are_named_and_written_as_they_should() {
    let (ok, said) = python(&[".github/scripts/changelog.py", "check"], &root());
    assert!(ok, "changelog.d:\n{said}");
}
