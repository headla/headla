//! The Lucide icon set the admin ships is pinned like every other dependency (OWASP ASVS 5.0.0 V15.2,
//! CONTRIBUTING "Dependencies"): `admin/assets/lucide/VERSION` records the release, its source, its
//! commit and the SHA-256 of `icons.json`, and `NOTICE` and `docs/lucide.md` say the same. A silent
//! change to the file, or a change of the record in one place only, fails here.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

/// Found when the test runs, not when it was built (a shared target folder may hold a build from another checkout).
fn root() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The value of a `key: value` line of the VERSION file.
fn recorded(version_file: &str, key: &str) -> String {
    version_file
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}: ")))
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[test]
fn the_lucide_icon_set_is_the_recorded_release() {
    let record = read("admin/assets/lucide/VERSION");
    let (version, hash) = (
        recorded(&record, "lucide"),
        recorded(&record, "icons.json sha256"),
    );
    assert!(
        !version.is_empty() && version.split('.').count() == 3,
        "version: {version:?}"
    );
    assert_eq!(hash.len(), 64, "the checksum is not recorded: {hash:?}");
    let file = fs::read(root().join("admin/assets/lucide/icons.json")).unwrap_or_default();
    assert_eq!(
        sha256(&file),
        hash,
        "icons.json changed without a new record: see docs/lucide.md"
    );
    let json: Value = serde_json::from_slice(&file).unwrap_or_default();
    let icons = json["icons"].as_object().map_or(0, |o| o.len());
    assert_eq!(
        icons.to_string(),
        recorded(&record, "icons"),
        "the number of icons"
    );
    let source = recorded(&record, "source");
    assert!(
        source.contains(&format!("/tags/{version}.tar.gz")),
        "{source}"
    );
    assert_eq!(recorded(&record, "commit").len(), 40);
}

#[test]
fn notice_and_the_update_guide_say_the_same_as_the_record() {
    let record = read("admin/assets/lucide/VERSION");
    let (version, hash) = (
        recorded(&record, "lucide"),
        recorded(&record, "icons.json sha256"),
    );
    let notice = read("NOTICE");
    assert!(
        notice.contains(&format!("Lucide icon set, version {version}")),
        "NOTICE: version"
    );
    assert!(notice.contains(&hash), "NOTICE: checksum");
    let guide = read("docs/lucide.md");
    for (what, text) in [
        ("version", version),
        ("checksum", hash),
        ("source", recorded(&record, "source")),
        ("commit", recorded(&record, "commit")),
    ] {
        assert!(
            guide.contains(&text),
            "docs/lucide.md lacks the {what}: {text}"
        );
    }
    assert!(guide.contains(".github/scripts/lucide-pack.py"));
}

#[test]
fn one_changed_byte_gives_another_checksum() {
    let mut file = fs::read(root().join("admin/assets/lucide/icons.json")).unwrap_or_default();
    let before = sha256(&file);
    assert!(!file.is_empty());
    file[10] ^= 1;
    assert_ne!(sha256(&file), before);
    assert_eq!(
        recorded("a: 1\nicons.json sha256: abc \n", "icons.json sha256"),
        "abc"
    );
}
