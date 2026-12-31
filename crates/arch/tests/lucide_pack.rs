//! The Lucide packing script (`.github/scripts/lucide-pack.py`) on a tiny source tree: shapes without
//! white space, `$group:` and `$extends:` markers expanded, the first eight tags kept as words with no
//! repeats, categories joined, names sorted and the same bytes on every run.

use headla_arch::source_scan::root;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SVG: &str = "<svg\n  xmlns=\"http://www.w3.org/2000/svg\"\n  width=\"24\"\n>\n  <path d=\"M1 1\" />\n  <circle cx=\"2\" cy=\"2\" r=\"3\" />\n</svg>\n";

fn put(dir: &Path, name: &str, text: &str) {
    assert!(fs::create_dir_all(dir.join(name).parent().unwrap_or(dir)).is_ok());
    assert!(fs::write(dir.join(name), text).is_ok(), "{name}");
}

fn pack(source: &Path, out: &Path) -> String {
    let run = Command::new("python3")
        .arg("-I")
        .arg(root().join(".github/scripts/lucide-pack.py"))
        .arg(source)
        .arg(out)
        .output();
    let run = run.unwrap_or_else(|e| panic!("python3 is needed for the pack script: {e}"));
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    fs::read_to_string(out).unwrap_or_default()
}

fn tree(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lucide-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    put(
        &dir,
        "groups/letter.json",
        "{\"tags\": [\"alphabet\", \"font size\", \"text\"]}",
    );
    put(&dir, "icons/b-icon.svg", SVG);
    put(
        &dir,
        "icons/b-icon.json",
        "{\"tags\": [\"$group:letter\", \"font\", \"size\", \"a\", \"b\", \"c\", \"d\", \"e\", \"f\"], \"categories\": [\"text\", \"design\"]}",
    );
    put(&dir, "icons/a-icon.svg", SVG);
    put(
        &dir,
        "icons/a-icon.json",
        "{\"tags\": [\"$extends:b-icon\", \"own\"], \"categories\": [\"$extends:b-icon\", \"extra\"]}",
    );
    dir
}

#[test]
fn the_script_packs_shapes_keywords_and_categories() {
    let source = tree("pack");
    let out = source.join("out.json");
    let text = pack(&source, &out);
    let shapes = "<path d=\\\"M1 1\\\"/><circle cx=\\\"2\\\" cy=\\\"2\\\" r=\\\"3\\\"/>";
    // b-icon: tags alphabet, font size, text, font, size, a, b, c (eight); words once each.
    let b = format!("\"b-icon\":[\"{shapes}\",\"alphabet font size text a b c\",\"text design\"]");
    // a-icon extends b-icon: its resolved tags are b's nine plus "own", the first eight kept.
    let a = format!(
        "\"a-icon\":[\"{shapes}\",\"alphabet font size text a b c\",\"text design extra\"]"
    );
    assert_eq!(text, format!("{{\"icons\":{{{a},{b}}}}}"));
    assert_eq!(pack(&source, &out), text, "the same bytes every time");
    let _ = fs::remove_dir_all(&source);
}

#[test]
fn a_missing_group_fails_instead_of_writing_a_file() {
    let source = tree("bad");
    put(&source, "icons/c-icon.svg", SVG);
    put(
        &source,
        "icons/c-icon.json",
        "{\"tags\": [\"$group:nowhere\"]}",
    );
    let out = source.join("out.json");
    let run = Command::new("python3")
        .arg("-I")
        .arg(root().join(".github/scripts/lucide-pack.py"))
        .arg(&source)
        .arg(&out)
        .output();
    assert!(run.is_ok_and(|r| !r.status.success()));
    assert!(!out.exists());
    let _ = fs::remove_dir_all(&source);
}
