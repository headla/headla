//! The log export sinks are a registry (issue #189): a sink is one module in
//! `crates/services/src/activity/export/sinks/` that names the variables it reads, builds itself and checks them. The code around the
//! registry (the settings, the exporter, the code that reads the environment in the server) names no sink and no variable of one, and
//! every sink has a heading in the reference page that is written from the registry.

use headla_arch::registries::{entry_ids, headings, problems};
use headla_arch::source_scan::{files, root};
use std::fs;

/// The lines of the code of `text` (above its tests, without comment lines) that write a variable of the log export.
fn variables_in(path: &str, text: &str) -> Vec<String> {
    let code = text.split("#[cfg(test)]").next().unwrap_or(text);
    code.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim_start().starts_with("//") && l.contains("HEADLA_LOG_EXPORT_"))
        .map(|(n, l)| format!("{path}:{}: {}", n + 1, l.trim()))
        .collect()
}

fn names_a_variable(path: &str) -> Vec<String> {
    variables_in(
        path,
        &fs::read_to_string(root().join(path)).unwrap_or_default(),
    )
}

#[test]
fn nothing_outside_the_sinks_names_a_variable_of_one() {
    let mut found = vec![];
    for path in [
        "crates/services/src/activity/export/mod.rs",
        "crates/services/src/activity/export/settings.rs",
        "crates/services/src/activity/export/run.rs",
        "crates/server/src/export/mod.rs",
    ] {
        found.extend(names_a_variable(path));
    }
    // The build finds the files of variables by itself (issue #297), so every file of the folder is read, not a list of them.
    let vars = files("crates/server/src/config/vars", &["rs"]);
    for name in ["mod.rs", "activity.rs", "system.rs"] {
        assert!(
            vars.iter().any(|(p, _)| p.ends_with(name)),
            "{name} was not read"
        );
    }
    for (path, text) in &vars {
        found.extend(variables_in(path, text));
    }
    assert!(
        found.is_empty(),
        "a new sink would edit these:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_planted_variable_in_the_settings_is_found_and_comments_and_tests_are_not() {
    let text = "// HEADLA_LOG_EXPORT_FILE in a comment\nlet f = var(\"HEADLA_LOG_EXPORT_FILE\");\n#[cfg(test)]\nlet t = \"HEADLA_LOG_EXPORT_URL\";\n";
    assert_eq!(variables_in("x.rs", text).len(), 1);
    assert!(variables_in("x.rs", "// only HEADLA_LOG_EXPORT_FILE here\n").is_empty());
}

#[test]
fn every_log_export_sink_has_a_heading_in_the_reference_page() {
    let code = entry_ids("crates/services/src/activity/export/sinks");
    assert!(code.contains("file") && code.contains("webhook"));
    let found = problems(
        "log export sink",
        &code,
        &[(
            "heading in the reference page",
            headings("docs/reference/log-export.md"),
        )],
    );
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}
