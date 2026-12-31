//! Tests of the private files, each in a folder that is made for it and cleared at the end. What belongs to the whole process (the umask,
//! the largest file it may write) is set for a second run of the test, in a process of its own. They are not next to the code because they need
//! the folder for temporary files, and nothing in `core/src` reads the environment.

#![cfg(unix)]

use headla_core::files::private::{write, write_once, write_once_by};
use headla_testroot::again::passes_again;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A folder of its own for one test; `nested` in it is not made yet.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let name = format!("headla-private-test-{}", uuid::Uuid::new_v4().simple());
        Folder(std::env::temp_dir().join(name))
    }

    fn nested(&self) -> PathBuf {
        self.0.join("nested")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The rights of `path`, without its kind.
fn rights(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The closest test, `a_kept_file_and_a_folder_made_for_it_are_open_to_their_own_account_only` of the local driver, is in a crate whose
/// tests the merge gate does not run for a change here.
#[test]
fn a_private_file_and_the_folders_made_for_it_are_open_to_their_own_account_only() {
    let folder = Folder::new();
    let nested = folder.nested();
    let written = write(&nested, "k1", b"first").unwrap();
    assert_eq!(written, nested.join("k1"));
    assert_eq!(std::fs::read(&written).unwrap(), b"first");
    assert_eq!(rights(&folder.0), 0o700, "a folder above it, made with it");
    assert_eq!(rights(&nested), 0o700);
    assert_eq!(rights(&written), 0o600);
    // Issue #1863: a file that is written once stays as the first writer left it.
    let once = |name: &str, bytes| write_once(&nested, name, bytes);
    assert!(once("m", b"first").unwrap() && !once("m", b"second").unwrap());
    assert_eq!(std::fs::read(nested.join("m")).unwrap(), b"first");
    assert_eq!(rights(&nested.join("m")), 0o600);
    assert!(
        once("no-folder/m", b"x").is_err(),
        "not a file that is there"
    );
    assert_eq!(names(&nested), ["k1", "m"], "no temporary file is left");
}

/// Issue #1863: a marker that is half written would stop every later start. The closest test, the one above, reads a file only after it is
/// written; this one looks at the folder while the file gets its name, on a file system with links and on one without.
#[test]
fn a_file_that_is_written_once_is_whole_when_it_gets_its_name() {
    let folder = Folder::new();
    let nested = folder.nested();
    let no_links = || Err(std::io::ErrorKind::Unsupported.into());
    for (name, links) in [("linked", true), ("renamed", false)] {
        let once = |bytes: &'static [u8]| {
            write_once_by(&nested, name, bytes, |from, to| {
                assert_eq!(std::fs::read(from).unwrap(), bytes, "{name}: whole");
                if links {
                    std::fs::hard_link(from, to)
                } else {
                    no_links()
                }
            })
        };
        assert!(once(b"first").unwrap(), "{name}");
        assert!(!once(b"second").unwrap(), "{name}");
        assert_eq!(std::fs::read(nested.join(name)).unwrap(), b"first");
        assert_eq!(rights(&nested.join(name)), 0o600, "{name}");
    }
    assert_eq!(names(&nested), ["linked", "renamed"]);
}

#[test]
fn a_loose_umask_opens_neither_the_private_file_nor_its_folder() {
    let name = "a_private_file_and_the_folders_made_for_it_are_open_to_their_own_account_only";
    passes_again(name, "umask 000");
}

/// Issue #1619. A new test: the closest, `a_file_is_kept_read_back_replaced_and_missing_ones_are_none` of the local driver, has no write
/// that fails. The large write fails only in the run of the test below; here it shows that the same write is otherwise fine.
#[test]
fn a_write_that_fails_leaves_the_file_as_it_was_and_no_temporary_file() {
    let folder = Folder::new();
    let nested = folder.nested();
    let written = write(&nested, "k1", b"first").unwrap();
    std::fs::create_dir(nested.join("taken")).unwrap();
    assert!(
        write(&nested, "taken", b"x").is_err(),
        "a folder has the name"
    );
    assert_eq!(names(&nested), ["k1", "taken"], "after a failed rename");
    let large = vec![7; 1 << 16];
    let failed = write(&nested, "k1", &large).is_err();
    assert_eq!(names(&nested), ["k1", "taken"], "after the large write");
    let expected = if failed { b"first".to_vec() } else { large };
    assert_eq!(std::fs::read(&written).unwrap(), expected);
    // Issue #1863: a file that is written once and does not fit leaves no part of it, or its name would be taken for ever.
    let once = write_once(&nested, "once", &vec![7; 1 << 16]);
    assert_eq!(once.is_err(), failed, "{once:?}");
    assert_eq!(nested.join("once").exists(), !failed);
    println!("the large write failed: {failed}");
}

/// A limit on the size of a file stands in for a full disk: the file is made, and then its bytes do not fit. The signal of the limit is
/// ignored, so the write answers an error.
#[test]
fn a_disk_with_no_room_leaves_no_temporary_file() {
    let name = "a_write_that_fails_leaves_the_file_as_it_was_and_no_temporary_file";
    let said = passes_again(name, "trap '' XFSZ && ulimit -f 8");
    assert!(said.contains("the large write failed: true"), "{said}");
}
