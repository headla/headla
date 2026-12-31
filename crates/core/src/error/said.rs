//! What a refused body or query is told, and beside it the missing key it names. The words cut a long key (issue #1705), so the log, which
//! looks for the reason of the refusal by that key (issue #1429), gets it whole from here.

use super::ApiError;
use std::fmt;

/// The words of a refusal. They are all that is shown; the key is for the log's search only and is never written.
/// The default says nothing, like that of a `String`; with it the merge gate can break each function that makes these words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    words: String,
    missing: Option<String>,
}

impl Said {
    /// `words` that refuse `key` as one that does not exist.
    pub(crate) fn of_missing(key: &str, words: String) -> Said {
        Said {
            words,
            missing: Some(key.to_string()),
        }
    }
}

impl From<String> for Said {
    fn from(words: String) -> Said {
        Said {
            words,
            missing: None,
        }
    }
}

impl From<&str> for Said {
    fn from(words: &str) -> Said {
        Said::from(words.to_string())
    }
}

impl From<Said> for String {
    fn from(said: Said) -> String {
        said.words
    }
}

impl std::ops::Deref for Said {
    type Target = str;

    fn deref(&self) -> &str {
        &self.words
    }
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.words)
    }
}

impl ApiError {
    /// The key this refuses as one that does not exist, whole and as it was sent (`author.email`); None for any other refusal. For the log's
    /// search, never for an answer: it can be as long as the request.
    pub fn missing_key(&self) -> Option<&str> {
        match self {
            ApiError::InvalidPayload(said) | ApiError::InvalidQuery(said) => {
                said.missing.as_deref()
            }
            _ => None,
        }
    }
}
