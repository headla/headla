//! The log transport: the message goes to the log and to a folder, as a `.txt` that is easy to read and an `.eml`
//! that is the real message.

use super::{build, MailTransport};
use crate::{MailError, Rendered};
use async_trait::async_trait;
use headla_core::files::private;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A file name part made of safe characters only.
fn file_safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '@' || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect()
}

/// Write the message to the log and to `dir`: a `.txt` (headers and the text,
/// easy to read) and an `.eml` (the real message). Returns the `.txt` path.
pub async fn send_log(
    dir: &Path,
    from: &str,
    to: &str,
    r: &Rendered,
) -> Result<PathBuf, MailError> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let message = build(from, to, r)?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let stem = format!(
        "{millis}-{}-{}",
        COUNTER.fetch_add(1, Ordering::Relaxed),
        file_safe(to)
    );
    let readable = format!(
        "From: {from}\nTo: {to}\nSubject: {}\nMessage-ID: {}\n\n{}",
        r.subject, r.message_id, r.text
    );
    tracing::info!(to, subject = %r.subject, "email (log transport)\n{readable}");
    // A message can hold a one-time link (an invite, a password reset), so only Headla's own account reads the files (issue #1619).
    let write = |name: String, bytes: Vec<u8>| {
        private::write(dir, &name, &bytes).map_err(|e| MailError::Write(e.to_string()))
    };
    write(format!("{stem}.eml"), message.formatted())?;
    write(format!("{stem}.txt"), readable.into_bytes())
}

/// The log transport of one folder and one from address.
#[derive(Debug, Clone)]
pub struct LogTransport {
    dir: PathBuf,
    from: String,
}

impl LogTransport {
    pub fn new(dir: PathBuf, from: &str) -> LogTransport {
        LogTransport {
            dir,
            from: from.to_string(),
        }
    }
}

#[async_trait]
impl MailTransport for LogTransport {
    async fn send(&self, to: &str, r: &Rendered) -> Result<(), MailError> {
        send_log(&self.dir, &self.from, to, r).await.map(|_| ())
    }
}
