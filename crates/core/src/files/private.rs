//! A file on this machine's disk that only the account Headla runs as can read (issues #1497 and #1619): an uploaded file of the local driver,
//! an email the log transport writes down. Another account of the machine would read them past every grant and row policy. The rights are
//! there from the start, so there is no moment when somebody else can open the file. Windows keeps the rights of the folder it is made in.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Write `bytes` as the file `name` of `folder` and answer its path. The folder, and those above it that are missing, are made with the
/// rights `0700`; one that exists keeps its rights. The file has `0600`. It is written under a temporary name that starts with a dot and
/// moved into place, so a reader never sees half of it, and a write that fails leaves the file as it was and no temporary file.
pub fn write(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    make_folder(folder)?;
    let to = folder.join(name);
    let temp = temporary(folder, name);
    write_new(&temp, bytes)
        .and_then(|()| std::fs::rename(&temp, &to))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })?;
    Ok(to)
}

/// Write `bytes` as the file `name` of `folder` when there is no such file: false when there is one, which stays as it is. Of several writers at
/// the same time one is told true (issue #1863). The folder and the file get the rights that [`write`] gives them. As with [`write`], a reader
/// never sees half of the file, and neither a write that fails nor a machine that stops leaves a part of it under its name.
pub fn write_once(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<bool> {
    write_once_by(folder, name, bytes, |from, to| std::fs::hard_link(from, to))
}

/// [`write_once`], where `link` gives the whole file its name, and fails when the name is taken. A file system without links (exFAT, some
/// network folders) always refuses that: there a name that is free is given by a rename, and only two writers at the very same moment can both
/// be told true.
pub fn write_once_by(
    folder: &Path,
    name: &str,
    bytes: &[u8],
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    make_folder(folder)?;
    let (temp, to) = (temporary(folder, name), folder.join(name));
    let placed = write_new(&temp, bytes).and_then(|()| match link(&temp, &to) {
        Ok(()) => Ok(true),
        Err(_) if to.try_exists()? => Ok(false),
        Err(_) => std::fs::rename(&temp, &to).map(|()| true),
    });
    // The second name of a file that was linked, or a file that got no name.
    let _ = std::fs::remove_file(&temp);
    placed
}

/// A temporary name for the file `name`. It is unique for each write, so two writes of one file never share a temporary one.
fn temporary(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!(".{name}.{}.part", uuid::Uuid::new_v4().simple()))
}

fn make_folder(folder: &Path) -> std::io::Result<()> {
    let mut maker = std::fs::DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    maker.create(folder)
}

/// Write the file `path`, which must not be there yet. When this fails after the file is made (the disk is full), a part of it is left.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}
