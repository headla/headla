//! The folder of the review pictures does not depend on the folder the check runs in.

use super::*;

// The closest test is `from_running` in crates/testroot, which checks only where a crate is found; the folder of the pictures is a
// fact of this crate (the root `shots/`), so the test is here.
#[test]
fn the_pictures_go_to_the_root_shots_folder_whatever_the_folder_of_the_run() {
    let dir = review_path(245);
    assert!(dir.is_absolute(), "{}", dir.display());
    assert!(dir.ends_with("shots/review-245"), "{}", dir.display());
    let root = dir.parent().and_then(Path::parent).expect("a root");
    assert!(root.join("Cargo.lock").is_file(), "{}", root.display());
    assert!(root.join("crates/check").is_dir(), "{}", root.display());
    // A crate folder too short to have a root is kept as it is, never turned into a relative folder.
    assert_eq!(repo_root(Path::new("/a")), PathBuf::from("/a"));
}
