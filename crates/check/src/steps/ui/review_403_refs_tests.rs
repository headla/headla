//! Tests of the reference pictures of the look review of issue #403 (`review_403_refs.rs`); each reads a folder of its own.

use super::super::review_403::wanted;
use super::*;
use std::cell::Cell;
use std::path::PathBuf;

const WANTED: [(&str, u32); 3] = [("text-input", 1440), ("text-input", 390), ("pin-input-error", 390)];

/// A folder of its own for one test, empty.
fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("review-403-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A `make` that only notes it was called.
fn marking(called: &Cell<bool>) -> impl FnOnce() -> Result<(), String> + '_ {
    move || {
        called.set(true);
        Ok(())
    }
}

/// What `make.sh` leaves behind: every wanted picture and, last, the checksums of the page it was made from.
fn make_into(dir: &Path) -> Result<(), String> {
    for name in missing(dir, &WANTED) {
        std::fs::write(dir.join(name), b"").unwrap();
    }
    std::fs::write(dir.join(STAMP), stamp()).unwrap();
    Ok(())
}

// The checksum must be the one `cksum` prints, which `make.sh` writes: these are its values for no bytes and for "123456789".
#[test]
fn the_checksum_is_the_one_cksum_prints() {
    assert_eq!(cksum(b""), 4_294_967_295);
    assert_eq!(cksum(b"123456789"), 930_766_865);
    assert!(stamp().ends_with(&format!("{} package-lock.json\n", SOURCES[4].1.len())), "{}", stamp());
}

// Moved here from `review_403.rs` (issue #520) with the functions it tests, which now take the pictures the step wants.
#[test]
fn a_missing_reference_fails_the_step_and_is_named() {
    let dir = folder("pair");
    let (kept, out) = (dir.join("kept"), dir.join("out"));
    let all = wanted();
    let absent = missing(&dir.join("absent"), &all);
    assert!(absent.contains(&"mantine-text-input-390.png".to_string()), "an absent folder misses every reference");
    std::fs::create_dir_all(&kept).unwrap();
    for (reference, width) in &all {
        std::fs::write(kept.join(format!("mantine-{reference}-{width}.png")), reference).unwrap();
    }
    assert!(missing(&kept, &all).is_empty());
    // Every pair is made: each reference lands in the pictures' folder, beside the picture of its control.
    pair(&kept, &out, &all).unwrap();
    for (reference, width) in &all {
        let copied = std::fs::read(out.join(format!("mantine-{reference}-{width}.png"))).unwrap();
        assert_eq!(copied, reference.as_bytes(), "{reference} at {width} px is not beside its picture");
    }
    // Deleting one reference fails the step, and the failure names the picture and the script that makes it.
    std::fs::remove_file(kept.join("mantine-pin-input-error-390.png")).unwrap();
    assert_eq!(missing(&kept, &all), ["mantine-pin-input-error-390.png"]);
    let failed = pair(&kept, &dir.join("out-2"), &all).unwrap_err();
    assert!(failed.contains("mantine-pin-input-error-390.png") && failed.contains(MAKE), "{failed}");
    std::fs::remove_dir_all(&dir).unwrap();
}

// Since issue #520 the pictures are kept in the repository, so CI asks for them too: it never makes them, and a missing or an
// outdated set fails there.
#[test]
fn a_missing_reference_is_named_and_ci_asks_for_none() {
    let dir = folder("missing");
    let calls = Cell::new(0);
    let count = || {
        calls.set(calls.get() + 1);
        Ok(())
    };
    let e = ensure(&dir.join("absent"), &WANTED, false, count).unwrap_err();
    assert!(e.contains("mantine-text-input-1440.png") && e.contains(MAKE), "{e}");
    assert_eq!(calls.get(), 0, "CI never makes the references");
    assert_eq!(missing(&dir, &WANTED), ["mantine-text-input-1440.png", "mantine-text-input-390.png", "mantine-pin-input-error-390.png"]);
    make_into(&dir).unwrap();
    assert!(missing(&dir, &WANTED).is_empty());
    assert_eq!(ensure(&dir, &WANTED, false, || Err("not called".into())), Ok(()), "CI takes pictures made from the kept page");
    std::fs::write(dir.join(STAMP), "1 2 app.jsx\n").unwrap();
    let e = ensure(&dir, &WANTED, false, || Err("not called".into())).unwrap_err();
    assert!(e.contains("older reference page") && e.contains(MAKE) && !e.contains("not called"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

// The closest test is the one above, which runs as CI does; this one is about when the pictures are made, which CI never does.
#[test]
fn the_references_are_made_once_and_a_deleted_one_fails_with_its_name() {
    let dir = folder("made");
    assert_eq!(ensure(&dir, &WANTED, true, || make_into(&dir)), Ok(()), "a machine without references makes them");
    let again = Cell::new(false);
    assert_eq!(ensure(&dir, &WANTED, true, marking(&again)), Ok(()));
    assert!(!again.get(), "references made from the kept page are not made again");
    std::fs::remove_file(dir.join("mantine-pin-input-error-390.png")).unwrap();
    let e = ensure(&dir, &WANTED, true, marking(&again)).unwrap_err();
    assert!(e.contains("mantine-pin-input-error-390.png") && e.contains(MAKE), "{e}");
    assert!(!e.contains("mantine-text-input-390.png"), "only the missing picture is named: {e}");
    assert!(!again.get(), "a deleted reference is a failure, not a reason to make them again");
    std::fs::remove_dir_all(&dir).unwrap();
}

// The closest test is the one above; this one changes the checksums of the page and lets the script fail, which it never does.
#[test]
fn a_changed_page_is_made_again_and_a_failed_script_is_named() {
    let dir = folder("changed");
    make_into(&dir).unwrap();
    std::fs::write(dir.join(STAMP), stamp().replace("app.jsx", "an-older-app.jsx")).unwrap();
    let again = Cell::new(false);
    assert_eq!(ensure(&dir, &WANTED, true, marking(&again)), Ok(()));
    assert!(again.get(), "a changed reference page makes the pictures again");
    std::fs::remove_file(dir.join(STAMP)).unwrap();
    std::fs::remove_file(dir.join("mantine-text-input-1440.png")).unwrap();
    let e = ensure(&dir, &WANTED, true, || Err("node: not found".into())).unwrap_err();
    assert!(e.contains("mantine-text-input-1440.png") && e.contains("failed: node: not found"), "{e}");
    make_into(&dir).unwrap();
    std::fs::write(dir.join(STAMP), stamp().replace(" run.mjs", " an-older-run.mjs")).unwrap();
    let e = ensure(&dir, &WANTED, true, || Err("npm ci: 1".into())).unwrap_err();
    assert!(e.contains(MAKE) && e.contains("failed: npm ci: 1"), "a changed run.mjs makes them again, and pictures from an older run do not hide its failure: {e}");
    std::fs::remove_dir_all(&dir).unwrap();
}
