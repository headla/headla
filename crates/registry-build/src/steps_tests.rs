//! Tests of the step registry generator on planted folders (closest to `generate_tests.rs`, which tests the registries of kinds: a step is not an
//! `ENTRY` of a trait, it is a file with a `STEPS` or an `AUTO` list, so this cannot be an extension of it): every file of a domain is a module,
//! only the ones that register something are in the lists, a new file is in the output with no other edit, and the output is the same every time.

use super::generate_steps;
use std::fs;
use std::path::{Path, PathBuf};

const STEP: &str = "pub const STEPS: &[crate::steps::StepInfo] = &[];\n";
const AUTO: &str = "pub const AUTO: &[crate::steps::Auto] = &[];\n";
/// A step written with the macro of `steps/auto.rs`, which declares its `AUTO` (issue #503).
const AUTO_STEP: &str = "crate::steps::auto_step!(\"c\", 1, |_c, _r| {});\n";

fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("registry-steps-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (f, text) in files {
        let path = root.join("src/steps").join(f);
        assert!(fs::create_dir_all(path.parent().unwrap_or(&root)).is_ok());
        assert!(fs::write(&path, text).is_ok());
    }
    assert!(fs::create_dir_all(root.join("out")).is_ok());
    root
}

fn run(root: &Path, file: &str) -> String {
    let made = generate_steps(root, &root.join("out"), "src/steps");
    assert!(made.is_ok(), "{made:?}");
    fs::read_to_string(root.join("out").join(file)).unwrap_or_default()
}

#[test]
fn every_file_of_a_domain_is_a_module_and_only_the_ones_that_register_are_listed() {
    let root = tree(
        "domain",
        &[
            ("items/mod.rs", "//! the domain\n"),
            ("items/b_step.rs", STEP),
            ("items/a_auto.rs", AUTO),
            ("items/c_macro.rs", AUTO_STEP),
            ("items/helper.rs", "fn nothing() {}\n"),
            ("items/folder/mod.rs", STEP),
            ("items/folder/more.rs", ""),
            ("items/b_step_tests.rs", ""),
            ("items/notes.txt", ""),
        ],
    );
    let text = run(&root, "steps_items.rs");
    let mods: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("pub mod "))
        .collect();
    assert_eq!(
        mods,
        ["a_auto;", "b_step;", "c_macro;", "folder;", "helper;"]
    );
    assert!(
        text.contains("    all.extend(b_step::STEPS);\n    all.extend(folder::STEPS);\n    all\n}"),
        "{text}"
    );
    assert!(
        !text.contains("helper::STEPS") && !text.contains("a_auto::STEPS"),
        "{text}"
    );
    assert!(
        text.contains("    all.extend(a_auto::AUTO);\n    all.extend(c_macro::AUTO);\n    all\n}"),
        "{text}"
    );
    assert!(text.contains("folder/mod.rs"), "{text}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_domain_with_a_list_of_its_own_lists_it_too() {
    let root = tree(
        "own",
        &[
            ("access/mod.rs", STEP),
            ("access/rls.rs", ""),
            ("access/permissions.rs", STEP),
        ],
    );
    let text = run(&root, "steps_access.rs");
    assert!(
        text.contains("    all.extend(STEPS);\n    all.extend(permissions::STEPS);\n"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_domains_are_put_together_and_a_new_file_is_in_the_output_with_no_other_edit() {
    let root = tree(
        "all",
        &[
            ("auth/mod.rs", ""),
            ("auth/login.rs", STEP),
            ("ui/mod.rs", ""),
            ("ui/tips.rs", STEP),
        ],
    );
    let first = run(&root, "steps_domains.rs");
    assert!(
        first.contains("pub mod auth;") && first.contains("pub mod ui;"),
        "{first}"
    );
    assert!(
        first.contains("all.extend(auth::steps());") && first.contains("all.extend(ui::autos());"),
        "{first}"
    );
    assert_eq!(first, run(&root, "steps_domains.rs"), "the same every time");
    assert!(fs::write(root.join("src/steps/ui/new_one.rs"), AUTO).is_ok());
    let text = run(&root, "steps_ui.rs");
    assert!(
        text.contains("pub mod new_one;") && text.contains("new_one::AUTO"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_bad_module_name_and_a_folder_with_no_domains_are_errors() {
    let root = tree("bad", &[("auth/mod.rs", ""), ("auth/Fine.rs", STEP)]);
    let made = generate_steps(&root, &root.join("out"), "src/steps");
    assert!(made.unwrap_err().contains("not a module name"));
    let _ = fs::remove_dir_all(&root);
    let root = tree("none", &[("mod.rs", "")]);
    let made = generate_steps(&root, &root.join("out"), "src/steps");
    assert!(made.unwrap_err().contains("no domains"));
    let _ = fs::remove_dir_all(&root);
}
