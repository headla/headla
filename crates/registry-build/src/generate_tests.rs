//! Tests of the registry generator on planted folders: files and folders become entries, helpers and
//! tests do not, a bad name or an empty folder is an error, and the output is the same every time.

use super::{generate, Folder};
use std::fs;
use std::path::{Path, PathBuf};

fn tree(name: &str, files: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("registry-build-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for f in files {
        let path = root.join("src/things").join(f);
        assert!(fs::create_dir_all(path.parent().unwrap_or(&root)).is_ok());
        assert!(fs::write(&path, "").is_ok());
    }
    assert!(fs::create_dir_all(root.join("out")).is_ok());
    root
}

fn folder() -> Folder<'static> {
    Folder {
        name: "things",
        dir: "src/things",
        entry_trait: "crate::Thing",
        rules_trait: None,
    }
}

fn run(root: &Path) -> Result<String, String> {
    generate(root, &root.join("out"), &[folder()])?;
    fs::read_to_string(root.join("out/things.rs")).map_err(|e| e.to_string())
}

#[test]
fn files_and_folders_are_entries_and_mod_rs_and_tests_are_not() {
    let root = tree(
        "entries",
        &[
            "zeta.rs",
            "alpha.rs",
            "long_one/mod.rs",
            "long_one/more.rs",
            "mod.rs",
            "alpha_tests.rs",
            "notes.txt",
        ],
    );
    let text = run(&root).unwrap_or_default();
    let names: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("pub mod "))
        .collect();
    assert_eq!(names, ["alpha;", "long_one;", "zeta;"]);
    assert!(text.contains("long_one/mod.rs"), "{text}");
    assert!(
        text.contains("&alpha::ENTRY,\n        &long_one::ENTRY,\n        &zeta::ENTRY,"),
        "{text}"
    );
    assert!(text.contains("Vec<&'static dyn crate::Thing>"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_output_is_the_same_every_time_and_follows_a_new_file() {
    let root = tree("same", &["a.rs"]);
    let first = run(&root);
    assert_eq!(first, run(&root));
    assert!(fs::write(root.join("src/things/b.rs"), "").is_ok());
    let second = run(&root).unwrap_or_default();
    assert!(second.contains("pub mod b;") && !first.unwrap_or_default().contains("pub mod b;"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_bad_name_an_empty_folder_and_a_missing_folder_are_errors() {
    let root = tree("bad", &["Fine.rs"]);
    assert!(run(&root).unwrap_err().contains("not a module name"));
    let _ = fs::remove_dir_all(&root);
    let root = tree("digit", &["1st.rs"]);
    assert!(run(&root).is_err());
    let _ = fs::remove_dir_all(&root);
    let root = tree("empty", &["mod.rs"]);
    assert!(run(&root).unwrap_err().contains("no entries"));
    let _ = fs::remove_dir_all(&root);
    let root = tree("missing", &[]);
    assert!(run(&root).unwrap_err().contains("cannot read"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_second_trait_gets_its_own_list() {
    let root = tree("rules", &["a.rs", "b.rs"]);
    let folder = Folder {
        rules_trait: Some("crate::ThingRules"),
        ..folder()
    };
    assert!(generate(&root, &root.join("out"), &[folder]).is_ok());
    let text = fs::read_to_string(root.join("out/things.rs")).unwrap_or_default();
    assert!(
        text.contains("fn rules() -> Vec<&'static dyn crate::ThingRules>"),
        "{text}"
    );
    assert_eq!(text.matches("&a::ENTRY,").count(), 2, "{text}");
    let _ = fs::remove_dir_all(&root);
}
