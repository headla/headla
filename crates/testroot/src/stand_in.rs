//! Commands of a documentation page carried out by a test: the programs they call that the test must not really run (`sudo`,
//! `systemctl`) are small scripts in the folder `bin` of the test, which the shell finds first.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// Write the stand-in `name` into the folder `bin` of `dir`: a shell script of the one line `line`.
pub fn program(dir: &Path, name: &str, line: &str) -> io::Result<()> {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin)?;
    let path = bin.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{line}\n"))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
}

/// A shell that carries out `commands` with the stand-ins of `dir` in the place of the real programs.
pub fn shell(dir: &Path, commands: &str) -> Command {
    let path = std::env::var("PATH").unwrap_or_default();
    let mut shell = Command::new("sh");
    shell.args(["-c", commands]);
    shell.env("PATH", format!("{}:{path}", dir.join("bin").display()));
    shell
}
