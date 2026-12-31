//! What can go wrong when text is sealed or opened.

/// A text that can't be sealed or opened (a wrong key, damaged text).
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
pub enum SecretError {
    #[error("sealed message: {0}")]
    Sealed(String),
}
