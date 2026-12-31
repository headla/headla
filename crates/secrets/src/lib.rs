//! Headla's secrets: the [`Keyring`] (the server secret that seals and signs now, and the secrets it
//! replaced, each with a key id) and the [`SecretBox`] that seals text with a key derived from it. They protect
//! the SMTP password, the two-factor secrets and the variables of a queued message, and they will protect the
//! secrets of sign-in providers and storage. `headla secret rotate` re-seals data under the current key.

mod error;
mod keyring;
mod secret_box;

pub use error::SecretError;
pub use keyring::{Key, Keyring};
pub use secret_box::{derive_key, SecretBox};
