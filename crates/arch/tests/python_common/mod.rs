//! A helper shared by the tests of parallel issues (issue #533): run the change log script with `python3`.

use std::path::Path;
use std::process::Command;

/// Runs `python3 <args>` in `dir`: whether it succeeded, and what it wrote (stdout, then stderr).
pub fn python(args: &[&str], dir: &Path) -> (bool, String) {
    let out = Command::new("python3").args(args).current_dir(dir).output();
    let out = out.unwrap_or_else(|e| panic!("python3 is needed for the change log script: {e}"));
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}
