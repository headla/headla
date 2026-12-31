//! The `file` sink (`HEADLA_LOG_EXPORT_FILE`): an append-only file of JSON lines.

use crate::activity::export::run::STORED;
use crate::activity::export::{Item, Sink, SinkKind, Values};
use async_trait::async_trait;
use headla_core::presentation::{option, OptionKind, OptionSpec};
use headla_core::transport::Allowed;
use headla_core::Entry;
use std::path::PathBuf;
use std::sync::Arc;

/// An append-only file of JSON lines. Each batch is written and flushed to disk before the offset
/// moves. The file is created for the owner only; making it append-only for everybody else
/// (`chattr +a`, a separate account that only reads) is the operator's.
#[derive(Debug)]
pub struct FileSink {
    pub path: PathBuf,
}

/// What marks the lines of one list in the file: their `kind`, the key of their order, and the key a line must
/// hold as `true` to count (a security line written before the events were stored, issue #422, holds the order
/// of its process instead of a stored id, and has no such key).
struct Mark {
    kind: &'static str,
    key: &'static str,
    flag: Option<&'static str>,
}

const ACTIVITY: Mark = Mark {
    kind: "activity",
    key: "id",
    flag: None,
};

const SECURITY: Mark = Mark {
    kind: "security",
    key: "seq",
    flag: Some(STORED),
};

/// The order of the last line of `mark` in `text` (the tail of the file).
fn last_of(text: &str, mark: &Mark) -> Option<i64> {
    text.lines().rev().find_map(|line| {
        let v: serde_json::Value = serde_json::from_str(line).ok()?;
        let marked = mark.flag.is_none_or(|flag| v[flag] == true);
        (v["kind"] == mark.kind && marked)
            .then(|| v[mark.key].as_i64())
            .flatten()
    })
}

/// The id of the last activity line in `text` (the tail of the file).
pub fn last_activity_id(text: &str) -> Option<i64> {
    last_of(text, &ACTIVITY)
}

/// The stored id of the last stored security line in `text` (the tail of the file).
pub fn last_security_id(text: &str) -> Option<i64> {
    last_of(text, &SECURITY)
}

/// How much of the end of the file is read to find the last line of a list.
const TAIL: u64 = 1 << 20;

fn read_tail(path: &PathBuf) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL)))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

impl FileSink {
    /// The order of the last line of `mark` the file holds, else 0.
    async fn tail_floor(&self, mark: &'static Mark) -> i64 {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || read_tail(&path))
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|tail| last_of(&tail, mark))
            .unwrap_or(0)
    }
}

fn append(path: &PathBuf, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_data()
}

#[async_trait]
impl Sink for FileSink {
    fn name(&self) -> &'static str {
        "file"
    }

    async fn floor(&self) -> i64 {
        self.tail_floor(&ACTIVITY).await
    }

    async fn security_floor(&self) -> i64 {
        self.tail_floor(&SECURITY).await
    }

    async fn deliver(&self, items: &[Item]) -> Result<(), String> {
        let text: String = items.iter().map(|i| format!("{}\n", i.line)).collect();
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || append(&path, &text))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("{}: {e}", self.path.display()))
    }
}

/// The kind of the `file` sink.
#[derive(Debug)]
pub struct File;

pub static ENTRY: File = File;

impl Entry for File {
    fn id(&self) -> &'static str {
        "file"
    }

    fn order(&self) -> u16 {
        10
    }
}

/// The variable of the file sink.
const PATH: &str = "HEADLA_LOG_EXPORT_FILE";

const OPTIONS: &[OptionSpec] = &[option(
    PATH,
    "The file the entries are appended to",
    OptionKind::Text,
)];

impl SinkKind for File {
    fn about(&self) -> &'static str {
        "An append-only file of JSON lines, created for its owner only, each batch flushed to disk before it counts as sent. Make it append-only for the application's account (`chattr +a`, or a file owned by another account that the application can only append to)."
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn build(&self, values: &Values) -> Option<Arc<dyn Sink>> {
        let path = values.get(PATH)?;
        Some(Arc::new(FileSink {
            path: PathBuf::from(path),
        }))
    }

    /// A file needs nothing else.
    fn check(&self, _values: &Values, _allowed: &Allowed) -> Result<Option<String>, String> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_security_line_of_a_tail_gives_the_security_floor() {
        let tail = "{\"kind\":\"security\",\"seq\":4,\"stored\":true}\n{\"kind\":\"activity\",\"id\":9}\n{\"kind\":\"security\",\"seq\":6,\"stored\":true}\n{\"kind\":\"activity\",\"id\":10}\n";
        assert_eq!(last_security_id(tail), Some(6));
        assert_eq!(last_security_id("{\"kind\":\"activity\",\"id\":10}\n"), None);
        // A line written before the events were stored holds the order of its process, not a stored id
        // (issue #422): it is not a floor, whatever its number.
        let old = "{\"kind\":\"security\",\"seq\":3,\"stored\":true}\n{\"kind\":\"security\",\"seq\":742}\n";
        assert_eq!(last_security_id(old), Some(3));
        assert_eq!(last_security_id("{\"kind\":\"security\",\"seq\":742}\n"), None);
    }

    #[test]
    fn the_last_activity_line_of_a_tail_gives_the_floor_whatever_follows_it() {
        let tail = "{\"kind\":\"activity\",\"id\":7}\n{\"kind\":\"security\",\"seq\":1}\n{\"kind\":\"activity\",\"id\":9}\n{\"kind\":\"security\",\"seq\":2}\n";
        assert_eq!(last_activity_id(tail), Some(9));
        assert_eq!(
            last_activity_id("{\"kind\":\"security\",\"seq\":2}\n"),
            None
        );
        assert_eq!(last_activity_id(""), None);
        // The tail may start in the middle of a line.
        assert_eq!(
            last_activity_id("le\":1}\n{\"kind\":\"activity\",\"id\":3}\n"),
            Some(3)
        );
    }
}
