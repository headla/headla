//! A program the self-test starts (a test browser or its driver), checked before it runs: the path has to lead to something, and a
//! program of the person at the desktop is refused both as the path is written and once its links are resolved. Shared by the
//! Chromium of `driver/find.rs` and the WebKit of `webkit/find.rs` (issue #390).

use std::io;
use std::path::{Path, PathBuf};

/// `path` as it was written, when it leads somewhere and `refuse` has nothing against it or its real place (`real`: the place once
/// links are resolved). The error calls the program `name` and has the path.
pub fn accepted(
    name: &str,
    path: PathBuf,
    real: impl Fn(&Path) -> io::Result<PathBuf>,
    refuse: impl Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    refuse(&path)?;
    refuse(&real(&path).map_err(|e| unresolved(name, &path, &e))?)?;
    Ok(path)
}

/// Why `path` could not be resolved, from the kind of `error`: a missing program, a link whose target is gone, a folder the run
/// may not read, or the system's own words for any other fault.
fn unresolved(name: &str, path: &Path, error: &io::Error) -> String {
    let at = path.display();
    match error.kind() {
        io::ErrorKind::NotFound if path.is_symlink() => {
            format!("{name} at {at} is a broken link: its target does not exist")
        }
        io::ErrorKind::NotFound => format!("{name} not found at {at}"),
        io::ErrorKind::PermissionDenied => {
            format!("no permission to read {name} at {at}: {error}")
        }
        _ => format!("cannot read {name} at {at}: {error}"),
    }
}
