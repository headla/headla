//! The keyring: the server secret that seals and signs now (the *current* key) and the secrets it
//! replaced (the *previous* keys), each with a short **key id**. Sealed data names the id of the
//! key it was sealed with (`v2:<id>:...`), so after a rotation old data still opens with the
//! previous key, and `headla secret rotate` re-seals it under the current one (NIST SP 800-57
//! Part 1 Rev. 5 section 5.3: a key has a cryptoperiod, after which it is replaced; OWASP
//! Cryptographic Storage Cheat Sheet, "Key Lifetimes and Rotation": keep an identifier with the
//! data, decrypt with the old key, re-encrypt with the new one).
//!
//! The id is derived from the secret (HKDF, RFC 5869, its own `info`), so it can be printed and
//! logged: it says nothing about the secret. Two different secrets have different ids.

use crate::secret_box::derive_key;
use std::fmt;

/// One secret and its id.
#[derive(Clone)]
pub struct Key {
    id: String,
    secret: Vec<u8>,
}

impl std::fmt::Debug for Key {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key")
            .field("id", &self.id)
            .field("secret", &"[redacted]")
            .finish()
    }
}

impl Key {
    pub fn new(secret: &[u8]) -> Key {
        let id = derive_key(secret, "key-id")[..4]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Key {
            id,
            secret: secret.to_vec(),
        }
    }

    /// The id: 8 hexadecimal characters.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn secret(&self) -> &[u8] {
        &self.secret
    }
}

/// The current key first, then the previous ones, newest first.
#[derive(Clone)]
pub struct Keyring {
    keys: Vec<Key>,
}

impl fmt::Debug for Keyring {
    /// The ids only: never the secrets.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keyring").field("ids", &self.ids()).finish()
    }
}

impl Keyring {
    /// A keyring with one key.
    pub fn single(secret: &[u8]) -> Keyring {
        Keyring::new(secret, &[])
    }

    /// `current` and the `previous` secrets (newest first). A secret that is listed twice counts once.
    pub fn new(current: &[u8], previous: &[&[u8]]) -> Keyring {
        let mut keys = vec![Key::new(current)];
        for secret in previous {
            let key = Key::new(secret);
            if !keys.iter().any(|k| k.id == key.id) {
                keys.push(key);
            }
        }
        Keyring { keys }
    }

    pub fn current(&self) -> &Key {
        &self.keys[0]
    }

    /// The keys that are not current.
    pub fn previous(&self) -> &[Key] {
        &self.keys[1..]
    }

    /// Every key, current first.
    pub fn all(&self) -> &[Key] {
        &self.keys
    }

    pub fn get(&self, id: &str) -> Option<&Key> {
        self.keys.iter().find(|k| k.id == id)
    }

    /// The ids, current first.
    pub fn ids(&self) -> Vec<&str> {
        self.keys.iter().map(|k| k.id.as_str()).collect()
    }
}

impl From<Vec<u8>> for Keyring {
    fn from(secret: Vec<u8>) -> Keyring {
        Keyring::single(&secret)
    }
}

impl From<&[u8]> for Keyring {
    fn from(secret: &[u8]) -> Keyring {
        Keyring::single(secret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &[u8] = b"0123456789abcdef0123456789abcdef";
    const B: &[u8] = b"another secret, long enough!!!!!";

    #[test]
    fn a_key_id_is_short_stable_and_different_for_another_secret() {
        let (a, b) = (Key::new(A), Key::new(B));
        assert_eq!(a.id().len(), 8);
        assert!(a.id().chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(a.id(), Key::new(A).id());
        assert_ne!(a.id(), b.id());
        assert!(
            !a.id().contains("30313233"),
            "the id is not the start of the secret"
        );
    }

    #[test]
    fn the_current_key_is_first_and_a_repeated_secret_counts_once() {
        let ring = Keyring::new(A, &[B, A, B]);
        assert_eq!(ring.current().secret(), A);
        assert_eq!(ring.previous().len(), 1);
        assert_eq!(ring.all().len(), 2);
        assert_eq!(ring.get(Key::new(B).id()).map(|k| k.secret()), Some(B));
        assert!(ring.get("deadbeef").is_none());
        assert_eq!(Keyring::single(A).previous().len(), 0);
    }

    #[test]
    fn debug_shows_the_ids_and_never_a_secret() {
        let shown = format!("{:?}", Keyring::new(A, &[B]));
        assert!(shown.contains(Key::new(A).id()) && shown.contains(Key::new(B).id()));
        assert!(
            !shown.contains("0123456789") && !shown.contains("another"),
            "{shown}"
        );
    }
}
