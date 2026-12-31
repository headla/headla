//! A self-signed certificate for `localhost` and its key (issue #531): one helper, included by `#[path]` from the unit tests
//! of `src/tls.rs` and from `tests/tls.rs`, which run in processes of their own, so the folders never meet.

use std::path::PathBuf;

/// A certificate for `localhost` and its key as PEM files in a new folder, and the certificate text.
pub fn pair(name: &str) -> (PathBuf, PathBuf, String) {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let dir = std::env::temp_dir().join(format!("headla-tls-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (cert, key) = (dir.join("cert.pem"), dir.join("key.pem"));
    let pem = made.cert.pem();
    std::fs::write(&cert, &pem).unwrap();
    std::fs::write(&key, made.signing_key.serialize_pem()).unwrap();
    (cert, key, pem)
}
