//! Tests of the local-disk driver, in a folder that is made for each test and cleared at the end.

use super::*;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;

/// A folder of its own for one test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        Folder(std::env::temp_dir().join(format!(
            "headla-files-test-{}",
            uuid::Uuid::new_v4().simple()
        )))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(root)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

#[tokio::test]
async fn a_file_is_kept_read_back_replaced_and_missing_ones_are_none() {
    let folder = Folder::new();
    let disk = LocalDisk::new(folder.0.join("nested"));
    assert_eq!(
        disk.get("k1", u64::MAX).await.unwrap(),
        None,
        "no folder yet"
    );
    disk.put("k1", b"first".to_vec()).await.unwrap();
    assert_eq!(
        disk.get("k1", u64::MAX).await.unwrap(),
        Some(b"first".to_vec())
    );
    disk.put("k1", b"second".to_vec()).await.unwrap();
    assert_eq!(
        disk.get("k1", u64::MAX).await.unwrap(),
        Some(b"second".to_vec())
    );
    assert_eq!(disk.get("other", u64::MAX).await.unwrap(), None);
    assert_eq!(
        names(&folder.0.join("nested")),
        ["k1"],
        "no temporary file is left"
    );
    let fresh = LocalDisk::new(folder.0.join("fresh"));
    crate::files::storage::tests::keeps_the_first(&fresh).await;
    assert_eq!(names(&folder.0.join("fresh")), ["m"]);
    let mode = std::fs::metadata(folder.0.join("fresh/m")).unwrap();
    assert_eq!(mode.permissions().mode() & 0o777, 0o600);
    // A disk that fails is an error, never a file that is not there: here the folder of the store is a file.
    std::fs::write(folder.0.join("plain"), b"x").unwrap();
    let broken = LocalDisk::new(folder.0.join("plain"));
    assert!(broken.get("k1", u64::MAX).await.is_err());
    assert!(broken.put_new("k1", vec![]).await.is_err());
    assert!(broken.size("k1").await.is_err());
    assert!(broken.read_range("k1", 0, 4).await.is_err());
}

/// Issue #289: a part of a file is read from the disk without the rest of it, also before the folder is made.
#[tokio::test]
async fn a_part_of_a_file_is_read_and_its_size_known() {
    let folder = Folder::new();
    crate::files::storage::tests::reads_parts(&LocalDisk::new(folder.0.join("nested")), "k").await;
}

#[tokio::test]
async fn a_key_that_is_a_path_never_reaches_the_disk() {
    let folder = Folder::new();
    let disk = LocalDisk::new(&folder.0);
    for bad in ["../escape", "a/b", "/etc/passwd", "..", ".hidden", ""] {
        assert!(disk.put(bad, b"x".to_vec()).await.is_err(), "{bad:?}");
        assert!(disk.get(bad, u64::MAX).await.is_err(), "{bad:?}");
        assert!(disk.forget(bad).await.is_err(), "{bad:?}");
        assert!(disk.size(bad).await.is_err(), "{bad:?}");
        assert!(disk.copies(bad).await.is_err(), "{bad:?}");
        assert!(disk.read_range(bad, 0, 1).await.is_err(), "{bad:?}");
    }
    assert!(
        !folder.0.join("escape").exists()
            && !folder.0.parent().is_some_and(|p| p.join("escape").exists())
    );
}

#[tokio::test]
async fn forgetting_a_key_takes_its_copies_and_nothing_else() {
    let folder = Folder::new();
    let disk = LocalDisk::new(&folder.0);
    for key in [
        "abc",
        "abc.w10-h-cover-c-",
        "abc.w20-h-cover-c-",
        "abcd",
        "ab",
    ] {
        disk.put(key, key.as_bytes().to_vec()).await.unwrap();
    }
    // Issue #1579: the copies are counted by the names alone. This folder may be read, and nothing be asked about the files in it.
    std::fs::set_permissions(&folder.0, Permissions::from_mode(0o400)).unwrap();
    let counted = (disk.copies("abc").await, disk.copies("ab").await);
    std::fs::set_permissions(&folder.0, Permissions::from_mode(0o700)).unwrap();
    assert_eq!((counted.0.unwrap(), counted.1.unwrap()), (2, 0));
    disk.forget("abc").await.unwrap();
    assert_eq!(names(&folder.0), ["ab", "abcd"]);
    disk.forget("abc").await.unwrap();
    // A write that stopped half way leaves a temporary file: it is not a key, and a folder in the store is not one either.
    std::fs::write(folder.0.join(".ab.123.part"), b"half").unwrap();
    std::fs::create_dir(folder.0.join("sub")).unwrap();
    let kept = disk.keys().await.unwrap();
    let mut listed: Vec<&str> = kept.iter().map(|k| k.key.as_str()).collect();
    listed.sort();
    assert_eq!(listed, ["ab", "abcd"]);
    assert!(kept
        .iter()
        .all(|k| k.age < std::time::Duration::from_secs(60)));
    let empty = LocalDisk::new(folder.0.join("never-made"));
    assert!(empty.keys().await.unwrap().is_empty(), "no folder, no keys");
    assert_eq!(empty.copies("abc").await.unwrap(), 0, "and no copies");
}

/// The rights of `path`, without its kind.
#[cfg(unix)]
fn rights(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Issue #1497 (ASVS V13.2.2). A new test: the closest, `a_file_is_kept_read_back_replaced_and_missing_ones_are_none`, runs on every
/// system, and this one is run a second time by the test below, so it holds nothing but the rights.
#[cfg(unix)]
#[tokio::test]
async fn a_kept_file_and_a_folder_made_for_it_are_open_to_their_own_account_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let nested = folder.0.join("nested");
    let disk = LocalDisk::new(&nested);
    disk.put("k1", b"first".to_vec()).await.unwrap();
    assert_eq!(rights(&folder.0), 0o700, "a folder above it, made with it");
    assert_eq!(rights(&nested), 0o700);
    assert_eq!(rights(&nested.join("k1")), 0o600);
    // What an earlier version left open: the folder keeps its rights (the start warns of it), a file kept again is closed.
    let open = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    open(&nested, 0o755);
    open(&nested.join("k1"), 0o644);
    disk.put("k1", b"second".to_vec()).await.unwrap();
    assert_eq!(rights(&nested), 0o755);
    assert_eq!(rights(&nested.join("k1")), 0o600);
}

/// The umask belongs to the whole process, so the test above runs again in a process of its own that takes no right away.
#[cfg(unix)]
#[test]
fn a_loose_umask_opens_neither_the_file_nor_the_folder() {
    let name = "files::local::tests::a_kept_file_and_a_folder_made_for_it_are_open_to_their_own_account_only";
    headla_testroot::again::passes_again(name, "umask 000");
}
