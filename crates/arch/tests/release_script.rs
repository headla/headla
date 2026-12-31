//! The release helper `.github/scripts/release.py` (issue #7), run on planted trees: the tag must name the workspace version, the notes
//! are the version's section of the change log, every binary is packed with the licence files (a `.zip` for Windows, a `.tar.gz`
//! elsewhere) whose bytes depend only on the input (issue #1029), and `SHA256SUMS` lists every asset of the release.
//!
//! The closest tests are `parallel_merges.rs` and `gate_script.rs`, which run the change log script and the gate script the same way;
//! they cannot be extended, because each is about its own script and this one is new.

mod python_common;

use headla_arch::source_scan::root;
use python_common::python;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\n### Fixed\n- not yet\n\n## [1.2.3] - 2027-01-04\n\n### Added\n- **Releases** (#7). \
                         Binaries.\n\n## [1.2.2] - 2026-12-01\n\n### Fixed\n- older\n";

/// A planted tree: a workspace manifest at `version`, the change log, the licence files and a binary in `bin/`.
fn tree(name: &str, version: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("release-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    assert!(fs::create_dir_all(dir.join("bin")).is_ok());
    let manifest =
        format!("[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{version}\"\n");
    for (file, text) in [
        ("Cargo.toml", manifest.as_str()),
        ("CHANGELOG.md", CHANGELOG),
        ("LICENSE.md", "licence"),
        ("NOTICE", "notice"),
        ("README.md", "readme"),
        ("bin/headla", "binary"),
        ("bin/headla.exe", "binary"),
    ] {
        assert!(fs::write(dir.join(file), text).is_ok());
    }
    dir
}

/// Runs the release script in `dir`: whether it succeeded, and what it wrote.
fn release(dir: &Path, args: &[&str]) -> (bool, String) {
    let script = root().join(".github/scripts/release.py");
    let script = script.to_string_lossy().into_owned();
    let mut all = vec!["-I", script.as_str()];
    all.extend_from_slice(args);
    python(&all, dir)
}

#[test]
fn the_tag_must_name_the_workspace_version() {
    let dir = tree("tag", "1.2.3");
    assert_eq!(
        release(&dir, &["check-tag", "v1.2.3"]),
        (true, String::new())
    );
    let (ok, said) = release(&dir, &["check-tag", "v1.2.4"]);
    assert!(
        !ok && said.contains("v1.2.4") && said.contains("1.2.3"),
        "{said}"
    );
    let (ok, said) = release(&dir, &["check-tag", "1.2.3"]);
    assert!(
        !ok && said.contains("v1.2.3"),
        "a tag without its v: {said}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_tag_is_checked_against_the_real_workspace_version() {
    let manifest = fs::read_to_string(root().join("Cargo.toml")).unwrap_or_default();
    let version = manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .map(|v| v.trim_end_matches('"').to_string())
        .unwrap_or_default();
    assert!(!version.is_empty(), "no workspace version in Cargo.toml");
    let (ok, said) = release(&root(), &["check-tag", &format!("v{version}")]);
    assert!(ok, "{said}");
}

#[test]
fn the_notes_are_the_section_of_the_version_in_the_change_log() {
    let dir = tree("notes", "1.2.3");
    let (ok, said) = release(&dir, &["notes", "1.2.3"]);
    assert!(ok, "{said}");
    assert_eq!(said, "### Added\n- **Releases** (#7). Binaries.\n");
    let (ok, said) = release(&dir, &["notes", "9.9.9"]);
    assert!(ok, "a version with no section yet: {said}");
    assert_eq!(said, "", "only the merged pull requests are listed then");
    let _ = fs::remove_dir_all(&dir);
}

/// The members of an archive, as Python's own `tarfile`/`zipfile` list them.
fn members(dir: &Path, archive: &str) -> String {
    let args: &[&str] = if archive.ends_with(".zip") {
        &["-I", "-m", "zipfile", "-l", archive]
    } else {
        &["-I", "-m", "tarfile", "-v", "-l", archive]
    };
    let (ok, said) = python(args, dir);
    assert!(ok, "{said}");
    said
}

/// Packs `binary` once more, past the next whole second (an archive stores its times in seconds): the bytes and the checksums are those
/// of the first run in `dist`, and the archive unpacks to the files that went in.
fn packs_the_same_again(dir: &Path, binary: &str, target: &str, archive: &str) {
    sleep(Duration::from_millis(2100));
    let (ok, said) = release(dir, &["package", binary, target, "1.2.3", "again"]);
    assert!(ok, "{said}");
    let bytes = |out: &str| fs::read(dir.join(out).join(archive)).unwrap_or_default();
    assert!(!bytes("dist").is_empty(), "{archive} was not written");
    assert!(
        bytes("dist") == bytes("again"),
        "{archive}: the same input gave other bytes"
    );
    let sums = |out: &str| {
        let (ok, said) = release(dir, &["checksums", out]);
        assert!(ok, "{said}");
        fs::read_to_string(dir.join(out).join("SHA256SUMS")).unwrap_or_default()
    };
    assert_eq!(sums("dist"), sums("again"));
    let module = if archive.ends_with(".zip") {
        "zipfile"
    } else {
        "tarfile"
    };
    let packed = format!("again/{archive}");
    let (ok, said) = python(&["-I", "-m", module, "-e", &packed, "unpacked"], dir);
    assert!(ok, "{said}");
    let folder = dir.join("unpacked").join(format!("headla-1.2.3-{target}"));
    for source in [binary, "LICENSE.md", "NOTICE", "README.md"] {
        let name = Path::new(source).file_name().unwrap_or_default();
        let unpacked = fs::read(folder.join(name)).unwrap_or_default();
        assert_eq!(
            unpacked,
            fs::read(dir.join(source)).unwrap_or_default(),
            "{source}"
        );
    }
}

#[test]
fn a_binary_is_packed_with_the_licence_in_a_folder_named_after_version_and_target() {
    let dir = tree("pack", "1.2.3");
    let target = "x86_64-unknown-linux-gnu";
    let (ok, said) = release(&dir, &["package", "bin/headla", target, "1.2.3", "dist"]);
    let name = format!("headla-1.2.3-{target}");
    assert!(ok, "{said}");
    assert_eq!(said.trim(), format!("dist/{name}.tar.gz"));
    let listed = members(&dir, &format!("dist/{name}.tar.gz"));
    for file in ["headla", "LICENSE.md", "NOTICE", "README.md"] {
        assert!(
            listed.contains(&format!("{name}/{file}")),
            "{file} missing: {listed}"
        );
    }
    assert!(
        listed.contains("rwxr-xr-x") && listed.contains(&format!("{name}/headla")),
        "the binary can be run: {listed}"
    );
    packs_the_same_again(&dir, "bin/headla", target, &format!("{name}.tar.gz"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_windows_binary_is_packed_in_a_zip() {
    let dir = tree("zip", "1.2.3");
    let target = "x86_64-pc-windows-msvc";
    let (ok, said) = release(
        &dir,
        &["package", "bin/headla.exe", target, "1.2.3", "dist"],
    );
    assert!(ok, "{said}");
    let archive = format!("dist/headla-1.2.3-{target}.zip");
    assert_eq!(said.trim(), archive);
    let listed = members(&dir, &archive);
    assert!(
        listed.contains(&format!("headla-1.2.3-{target}/headla.exe")),
        "{listed}"
    );
    assert!(listed.contains("LICENSE.md"), "{listed}");
    let name = archive.trim_start_matches("dist/");
    packs_the_same_again(&dir, "bin/headla.exe", target, name);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_binary_or_an_unknown_target_is_refused() {
    let dir = tree("refuse", "1.2.3");
    let (ok, said) = release(
        &dir,
        &[
            "package",
            "bin/nothing",
            "x86_64-unknown-linux-gnu",
            "1.2.3",
            "dist",
        ],
    );
    assert!(!ok && said.contains("bin/nothing"), "{said}");
    let (ok, said) = release(&dir, &["package", "bin/headla", "../x", "1.2.3", "dist"]);
    assert!(
        !ok && said.contains("../x"),
        "a target names no folder: {said}"
    );
    assert!(!dir.join("dist").join("headla-1.2.3-../x.tar.gz").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_checksums_list_every_asset_by_name_in_order() {
    let dir = tree("sums", "1.2.3");
    let dist = dir.join("dist");
    assert!(fs::create_dir_all(&dist).is_ok());
    assert!(fs::write(dist.join("b.zip"), "abc").is_ok());
    assert!(fs::write(dist.join("a.tar.gz"), "").is_ok());
    assert!(fs::write(dist.join("SHA256SUMS"), "stale").is_ok());
    let (ok, said) = release(&dir, &["checksums", "dist"]);
    assert!(ok, "{said}");
    // The SHA-256 test vectors of FIPS 180-2 (the empty message, and "abc").
    let want = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  a.tar.gz\n\
                ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  b.zip\n";
    assert_eq!(
        fs::read_to_string(dist.join("SHA256SUMS")).unwrap_or_default(),
        want
    );
    let _ = fs::remove_dir_all(&dir);
}

/// The channel of `version` (`latest`, `older` or `prerelease`) when the repository holds `tags`.
fn channel(name: &str, version: &str, tags: &str) -> String {
    let dir = tree(name, "1.2.0");
    assert!(fs::write(dir.join("tags.txt"), tags).is_ok());
    let (ok, said) = release(&dir, &["channel", version, "tags.txt"]);
    let _ = fs::remove_dir_all(&dir);
    assert!(ok, "{said}");
    said.trim().to_string()
}

#[test]
fn only_the_highest_released_version_moves_latest() {
    let tags = "v1.1.4\nv1.2.0\nv1.3.0-rc.1\nv1.9.0\nnot-a-version\nv1.10.0\n";
    assert_eq!(
        channel("newest", "1.10.0", tags),
        "latest",
        "the newest tag itself"
    );
    assert_eq!(channel("next", "1.10.1", tags), "latest");
    assert_eq!(
        channel("patch", "1.1.5", tags),
        "older",
        "a patch on an older line"
    );
    assert_eq!(
        channel("numeric", "1.9.1", tags),
        "older",
        "1.10 is above 1.9"
    );
    assert_eq!(channel("pre", "1.11.0-rc.1", tags), "prerelease");
    assert_eq!(channel("first", "0.1.0", ""), "latest", "the first release");
    let dir = tree("bad", "1.2.0");
    assert!(fs::write(dir.join("tags.txt"), "").is_ok());
    let (ok, said) = release(&dir, &["channel", "1.x", "tags.txt"]);
    assert!(!ok && said.contains("1.x"), "{said}");
    let _ = fs::remove_dir_all(&dir);
}
