//! Sealing text with a key derived from the server secret: AES-256-GCM, a fresh
//! random nonce each time. Used for the SMTP password at rest, the two-factor secrets and the
//! variables of a queued message (they hold one-time links, so they are not readable in the
//! job's payload on the Jobs page).
//!
//! The sealed form is `v2:<key id>:<hex of nonce and ciphertext>`. The id names the key of the
//! [`Keyring`] that sealed it, so data sealed before a rotation still opens with the previous key.
//! `v1:<hex>` (no id, written before keys had ids) opens by trying the keys in turn. New data is
//! always sealed with the current key.
//!
//! Each version of the format is one entry of the table [`VERSIONS`], with its derivation and its cipher (OWASP ASVS 5.0.0
//! V11.2.2). The first entry seals, every entry opens what it sealed, and a rotation seals the rest again. How a version is added is
//! in `docs/security/cryptography.md`, "A new version of the sealed format".

use crate::{Key, Keyring, SecretError};
use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use sha2::Sha256;

const NONCE_LEN: usize = 12;

/// One version of the sealed format.
struct Version {
    /// What a sealed value starts with, before the first colon.
    name: &'static str,
    /// Does a sealed value name its key? Only `v1` does not; a new version always does.
    names_key: bool,
    /// The key of this version from the secret and the purpose.
    derive: fn(&[u8], &str) -> [u8; 32],
    /// The bytes that are stored for a text, with whatever `open` needs beside the key; None when the cipher refuses.
    seal: fn(&[u8; 32], &[u8]) -> Option<Vec<u8>>,
    /// The text of bytes that `seal` made with the same key; None for anything else.
    open: fn(&[u8; 32], &[u8]) -> Option<Vec<u8>>,
}

const V2: Version = Version {
    name: "v2",
    names_key: true,
    derive: derive_key,
    seal: seal_aes_256_gcm,
    open: open_aes_256_gcm,
};

/// The cipher of `v2`, from before keys had ids.
const V1: Version = Version {
    name: "v1",
    names_key: false,
    ..V2
};

/// Every version that Headla reads, the newest first: that one seals. An entry is never changed or taken out while a database or a
/// backup may hold a value of it.
const VERSIONS: &[Version] = &[V2, V1];

/// AES-256-GCM with a fresh random nonce: the nonce, then the ciphertext.
fn seal_aes_256_gcm(key: &[u8; 32], plain: &[u8]) -> Option<Vec<u8>> {
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let sealed = Aes256Gcm::new(key.into()).encrypt(&nonce, plain).ok()?;
    Some([nonce.as_slice(), &sealed].concat())
}

fn open_aes_256_gcm(key: &[u8; 32], bytes: &[u8]) -> Option<Vec<u8>> {
    let (nonce, body) = bytes.split_at_checked(NONCE_LEN)?;
    let cipher = Aes256Gcm::new(key.into());
    cipher.decrypt(Nonce::from_slice(nonce), body).ok()
}

/// A key of the keyring as one version uses it.
#[derive(Clone)]
struct DerivedKey {
    id: String,
    key: [u8; 32],
}

/// The keys of one purpose for each version of the format, the newest version first; in each the current key first.
#[derive(Clone)]
pub struct SecretBox {
    versions: Vec<(&'static Version, Vec<DerivedKey>)>,
}

impl std::fmt::Debug for SecretBox {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretBox").finish_non_exhaustive()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// A 32-byte key from `secret` (HKDF-SHA256, RFC 5869) bound to `purpose`: the same secret
/// gives a different key for each use. The secret is never used as a key itself.
pub fn derive_key(secret: &[u8], purpose: &str) -> [u8; 32] {
    let mut key = [0u8; 32];
    // 32 bytes is far below the HKDF limit, so this cannot fail.
    let _ = Hkdf::<Sha256>::new(None, secret).expand(purpose.as_bytes(), &mut key);
    key
}

impl SecretBox {
    /// A box with one key, from `secret` (see [`derive_key`]), bound to `purpose`.
    pub fn new(secret: &[u8], purpose: &str) -> SecretBox {
        SecretBox::with_keys(&Keyring::single(secret), purpose)
    }

    /// A box that seals with the current key of `keys` and opens with any of them, each bound to
    /// `purpose`.
    pub fn with_keys(keys: &Keyring, purpose: &str) -> SecretBox {
        SecretBox::with_versions(keys, purpose, VERSIONS)
    }

    /// The same with the table `versions` in place of [`VERSIONS`]: the seam for a test of a later table.
    fn with_versions(keys: &Keyring, purpose: &str, versions: &'static [Version]) -> SecretBox {
        let derived = |version: &Version| {
            let of_key = |k: &Key| DerivedKey {
                id: k.id().to_string(),
                key: (version.derive)(k.secret(), purpose),
            };
            keys.all().iter().map(of_key).collect()
        };
        let versions = versions.iter().map(|v| (v, derived(v))).collect();
        SecretBox { versions }
    }

    /// The name of the version that seals now, the newest one: what every value sealed from now on starts with.
    pub fn newest_version() -> &'static str {
        VERSIONS[0].name
    }

    /// The version and the key that seal.
    fn current(&self) -> (&Version, &DerivedKey) {
        let (version, keys) = &self.versions[0];
        (version, &keys[0])
    }

    /// The id of the key that seals.
    pub fn current_id(&self) -> &str {
        &self.current().1.id
    }

    /// What a value sealed now starts with: the newest version and the id of the current key.
    fn prefix(&self) -> String {
        let (version, key) = self.current();
        format!("{}:{}:", version.name, key.id)
    }

    /// The sealed form of `plain`: the newest version, the id of the current key and the hex of what the cipher made.
    pub fn seal(&self, plain: &str) -> Result<String, SecretError> {
        let (version, key) = self.current();
        let sealed = (version.seal)(&key.key, plain.as_bytes())
            .ok_or_else(|| SecretError::Sealed("could not seal".into()))?;
        Ok(format!("{}{}", self.prefix(), hex(&sealed)))
    }

    /// The text that was sealed; an error for anything else (another key, a changed byte, a key
    /// that is no longer in the keyring: the message says which id it needs).
    pub fn open(&self, sealed: &str) -> Result<String, SecretError> {
        let bad = || SecretError::Sealed("cannot be opened with this key".into());
        let (name, rest) = sealed.split_once(':').ok_or_else(bad)?;
        let mut versions = self.versions.iter();
        let (version, keys) = versions.find(|(v, _)| v.name == name).ok_or_else(bad)?;
        let (keys, hexed) = if version.names_key {
            let (id, hexed) = rest.split_once(':').ok_or_else(bad)?;
            let key = keys.iter().find(|k| k.id == id).ok_or_else(|| {
                SecretError::Sealed(format!(
                    "was sealed with key {id}, which is not in the keyring (HEADLA_SECRET, HEADLA_SECRET_PREVIOUS or the keyring file)"
                ))
            })?;
            (std::slice::from_ref(key), hexed)
        } else {
            (keys.as_slice(), rest)
        };
        let bytes = unhex(hexed).ok_or_else(bad)?;
        let plain = keys.iter().find_map(|k| (version.open)(&k.key, &bytes));
        plain
            .and_then(|p| String::from_utf8(p).ok())
            .ok_or_else(bad)
    }

    /// Is `sealed` sealed with the current key and in the newest version of the format?
    pub fn is_current(&self, sealed: &str) -> bool {
        sealed.starts_with(&self.prefix())
    }

    /// `sealed` sealed again with the current key in the newest version; the same text when it already is. An error when
    /// it cannot be opened, so a rotation stops instead of losing data.
    pub fn reseal(&self, sealed: &str) -> Result<String, SecretError> {
        if self.is_current(sealed) {
            return Ok(sealed.to_string());
        }
        self.seal(&self.open(sealed)?)
    }
}

#[cfg(test)]
#[path = "secret_box_tests.rs"]
mod tests;
