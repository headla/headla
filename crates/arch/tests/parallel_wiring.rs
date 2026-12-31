//! The case behind issue #297, built in a temporary repository: two branches that each add a stylesheet, a service and an
//! environment variable merge without a conflict; the build finds both stylesheets and both files of variables from the files
//! alone, and both services are there, named only in their domain. The same two branches adding their service as a field of
//! `Services` do conflict (so this harness would see a conflict).
//!
//! Closest existing test: `two_branches_that_each_add_a_step_and_an_entry_merge_and_the_build_and_the_release_find_both` in
//! `parallel_merges.rs`. Its repository holds the self-test and the change log, not these files, and that file would pass
//! 300 lines with this case; the helpers both use are in `parallel_common`.

mod parallel_common;

use headla_registry_build::modules::generate_modules;
use headla_registry_build::styles::join;
use parallel_common::{branch, commit_main, folder, git};
use std::fs;
use std::path::{Path, PathBuf};

const SERVICES: &str = "crates/services/src/lib.rs";

/// A repository with the files the three kinds are wired in, committed on `main`.
fn base(name: &str) -> PathBuf {
    let dir = folder(
        name,
        &[
            "admin/styles",
            "crates/services/src",
            "crates/server/src/config",
        ],
    );
    commit_main(&dir);
    dir
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_default()
}

/// The files a branch named `name` adds for a feature of the domain `domain`: a stylesheet, a service and a variable.
fn feature(dir: &Path, name: &str, domain: &str) -> Vec<(String, String)> {
    let module = format!("crates/services/src/{domain}/mod.rs");
    vec![
        (
            format!("admin/styles/features/{name}.css"),
            format!(".{name}-page {{ margin: 0; }}\n"),
        ),
        (
            format!("crates/services/src/{domain}/{name}.rs"),
            "//! A service.\npub struct Svc;\nimpl crate::Wired for Svc {\n    fn wire(_: &crate::Wiring<'_>) -> Self {\n        Svc\n    }\n}\n"
                .to_string(),
        ),
        // The new module of the service is a `mod` line in its domain (the fourth list of the issue, left as it is).
        (module.clone(), format!("{}pub mod {name};\n", read(dir, &module))),
        (
            format!("crates/server/src/config/vars/{name}.rs"),
            format!("//! A variable.\nuse super::var;\npub fn {name}_var() -> Option<String> {{\n    var(\"HEADLA_{}\")\n}}\n", name.to_uppercase()),
        ),
    ]
}

fn add(dir: &Path, name: &str, files: &[(String, String)]) {
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    branch(dir, name, &files);
}

#[test]
fn two_branches_that_each_add_a_stylesheet_a_service_and_a_variable_merge_and_the_build_finds_both()
{
    let dir = base("wiring");
    let main_services = read(&dir, SERVICES);
    let one = feature(&dir, "one", "jobs");
    let two = feature(&dir, "two", "search");
    add(&dir, "one", &one);
    add(&dir, "two", &two);
    assert!(git(&dir, &["checkout", "-q", "one"]).0);
    let (merged, said) = git(&dir, &["merge", "--no-edit", "two"]);
    assert!(merged, "the two branches conflict:\n{said}");
    // Both services are there, each named by its domain, and neither branch named its service in lib.rs.
    for (domain, name) in [("jobs", "one"), ("search", "two")] {
        let service = read(&dir, &format!("crates/services/src/{domain}/{name}.rs"));
        assert!(service.contains("impl crate::Wired for Svc"), "{name} lost");
        let module = read(&dir, &format!("crates/services/src/{domain}/mod.rs"));
        let line = format!("pub mod {name};");
        assert!(module.lines().any(|l| l == line), "{line} lost:\n{module}");
    }
    assert_eq!(read(&dir, SERVICES), main_services);
    // The stylesheet joins both new files, after the files that order.txt names.
    let css = join(&dir.join("admin/styles")).unwrap_or_else(|e| format!("ERROR {e}"));
    let at = |needle: &str| css.find(needle).unwrap_or(usize::MAX);
    assert!(
        at(".one-page") < at(".two-page") && at(".two-page") < usize::MAX,
        "{css}"
    );
    // The build names the items of both new files of variables.
    let out = dir.join("out");
    assert!(fs::create_dir_all(&out).is_ok());
    let made = generate_modules(&dir.join("crates/server"), &out, "vars", "src/config/vars");
    assert!(made.is_ok(), "{made:?}");
    let vars = read(&out, "vars.rs");
    assert!(
        vars.contains("pub use one::*;") && vars.contains("pub use two::*;"),
        "{vars}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_same_two_branches_do_conflict_when_each_adds_its_service_as_a_field_of_services() {
    let dir = base("wiring-conflict");
    let text = read(&dir, SERVICES);
    let anchor = "    pub two_factor: TwoFactorService,\n";
    assert!(
        text.contains(anchor),
        "the field list of Services moved: update this test"
    );
    for name in ["one", "two"] {
        let field = format!("{anchor}    pub {name}: {name}::Svc,\n");
        add(
            &dir,
            name,
            &[(SERVICES.to_string(), text.replacen(anchor, &field, 1))],
        );
    }
    assert!(git(&dir, &["checkout", "-q", "one"]).0);
    assert!(
        !git(&dir, &["merge", "--no-edit", "two"]).0,
        "two fields added at one place must conflict, or this harness sees nothing"
    );
    let _ = fs::remove_dir_all(&dir);
}
