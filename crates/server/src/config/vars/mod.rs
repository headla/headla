//! The variables outside [`Config`](super::Config), one file per domain (issue #297): the server secret, the log export, the
//! log format, the address of the breach-check service, the retention of the activity list and the versions, the files and
//! the development switch. Each function reads the environment when it is called (like `Config::from_env`); the code that
//! needs a value asks here, so no other file touches the environment. A function that reads a secret is given the reader of the secrets.
//!
//! The build lists the files of this folder (`headla_registry_build::modules`) and names their public items here, so a new
//! variable is a function in its domain's file, or a new file, and no `mod` line or `pub use` list is edited.

use std::cell::RefCell;

/// The value of a variable; None when it is not set (or is not text). Only `config/` can call it: `config` re-exports every
/// item of this folder that is visible outside, and this one reads any variable by name.
pub(super) fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// What stands in a variable that is set but is not text, with `\u{FFFD}` for each part that cannot be read; else nothing. [`var`]
/// reads such a variable as "not set"; where that would switch a protection off, its check gets this text and refuses it.
pub(super) fn garbled(name: &str) -> String {
    match std::env::var(name) {
        Err(std::env::VarError::NotUnicode(value)) => value.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// The end of the name of the variable that names the file of a secret: `DATABASE_URL_FILE` for `DATABASE_URL`.
const BY_FILE: &str = "_FILE";

/// Reads the variables that hold a secret (issue #1502). A secret is marked by reading it with [`read`](Secrets::read) instead of
/// [`var`], or, in a registry, by declaring it with that registry's `secret`; it then has its `_FILE` form. What was wrong is kept, so
/// a caller reads all it needs and asks once at the end, with [`finish`](Secrets::finish).
#[derive(Default)]
pub(super) struct Secrets {
    problem: RefCell<Option<String>>,
    warnings: RefCell<Vec<String>>,
}

impl Secrets {
    /// The value of the variable `name`, or of the file that `<name>_FILE` names; None when neither is set (blank counts
    /// as not set), or when it cannot be read.
    pub(super) fn read(&self, name: &str) -> Option<String> {
        match secret_of(name) {
            Ok((value, warning)) => {
                self.warnings.borrow_mut().extend(warning);
                value
            }
            Err(why) => {
                self.problem.borrow_mut().get_or_insert(why);
                None
            }
        }
    }

    /// What to warn about, or why the start has to stop.
    pub(super) fn finish(self) -> Result<Vec<String>, String> {
        match self.problem.into_inner() {
            Some(why) => Err(why),
            None => Ok(self.warnings.into_inner()),
        }
    }
}

/// The value of a secret and a warning about its file. No message holds a value, nor what stands in the `_FILE` variable of a file that
/// cannot be read: it can be the secret itself, put there by mistake.
fn secret_of(name: &str) -> Result<(Option<String>, Option<String>), String> {
    let by_file = format!("{name}{BY_FILE}");
    let value = text_of(name)?;
    let Some(path) = text_of(&by_file)? else {
        return Ok((value, None));
    };
    if value.is_some() {
        return Err(format!(
            "{name} and {by_file} are both set: give the value one way"
        ));
    }
    let path = path.trim();
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{by_file}: the file it names cannot be read: {e}"))?;
    if text.trim().is_empty() {
        return Err(format!("{by_file}: the file it names is empty"));
    }
    let line = text.strip_suffix('\n').unwrap_or(&text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    let warning = open_to_all(path).map(|rights| {
        format!(
            "every account of this machine may read {path} ({rights}), which {by_file} names: take that right away (`chmod o-r`)"
        )
    });
    Ok((Some(line.to_string()), warning))
}

/// The text of a variable; None when it is not set or blank, so a default takes its place. One that is set but is not text is refused:
/// read as "not set", a default would take the place of a secret.
fn text_of(name: &str) -> Result<Option<String>, String> {
    match std::env::var(name) {
        Ok(text) => Ok(Some(text).filter(|t| !t.trim().is_empty())),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(_) => Err(format!("{name} is set, but it is not text")),
    }
}

/// The rights of the file at `path` (`0644`) when every account of the machine may read it.
fn open_to_all(path: &str) -> Option<String> {
    #[cfg(unix)]
    let mode =
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(path).ok()?.permissions());
    #[cfg(not(unix))]
    let mode = {
        let _ = path;
        0
    };
    (mode & 0o004 != 0).then(|| format!("{:04o}", mode & 0o777))
}

include!(concat!(env!("OUT_DIR"), "/vars.rs"));
