//! What may be uploaded (issue #3): the largest file and the types that are allowed. Both are set by the person who runs Headla
//! (`HEADLA_FILES_MAX_BYTES`, `HEADLA_FILES_TYPES`); a file is judged by what its bytes are (see `sniff`), never by what the sender said.

/// The largest file by default: 25 MiB.
pub const DEFAULT_MAX_BYTES: u64 = 25 * 1024 * 1024;

/// The types allowed by default: pictures a browser draws, the video and audio it plays (issue #964), PDF documents and plain text (also CSV).
pub const DEFAULT_TYPES: &str = concat!(
    "image/png,image/jpeg,image/gif,image/webp,",
    "video/mp4,video/x-m4v,video/quicktime,video/webm,video/ogg,audio/ogg,audio/mpeg,audio/wav,",
    "application/pdf,text/plain,text/csv"
);

/// The limits of an upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    pub max_bytes: u64,
    /// `image/png` or a whole family: `image/*`.
    pub types: Vec<String>,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_bytes: DEFAULT_MAX_BYTES,
            types: DEFAULT_TYPES.split(',').map(String::from).collect(),
        }
    }
}

/// Is this a media type or a family of them (`image/*`)?
fn is_pattern(text: &str) -> bool {
    let word = |w: &str| {
        !w.is_empty()
            && w.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-')
            })
    };
    match text.split_once('/') {
        Some((kind, "*")) => word(kind),
        Some((kind, sub)) => word(kind) && word(sub),
        None => false,
    }
}

impl Limits {
    /// The limits for the text of the two settings (None: the default of each); an error says which setting is wrong.
    pub fn from_text(max_bytes: Option<&str>, types: Option<&str>) -> Result<Limits, String> {
        let mut limits = Limits::default();
        if let Some(text) = max_bytes.map(str::trim).filter(|t| !t.is_empty()) {
            limits.max_bytes = text.parse::<u64>().ok().filter(|n| *n > 0).ok_or_else(|| {
                format!("HEADLA_FILES_MAX_BYTES is not a number of bytes above 0: {text:?}")
            })?;
        }
        if let Some(text) = types.map(str::trim).filter(|t| !t.is_empty()) {
            let list: Vec<String> = text
                .split(',')
                .map(|t| t.trim().to_ascii_lowercase())
                .collect();
            if let Some(bad) = list.iter().find(|t| !is_pattern(t)) {
                return Err(format!("HEADLA_FILES_TYPES holds {bad:?}, which is not a media type (image/png) or a family (image/*)"));
            }
            limits.types = list;
        }
        Ok(limits)
    }

    /// Is a file of this type allowed?
    pub fn allows(&self, content_type: &str) -> bool {
        self.types.iter().any(|t| match t.strip_suffix("/*") {
            Some(kind) => content_type.split_once('/').is_some_and(|(k, _)| k == kind),
            None => t == content_type,
        })
    }

    /// Is a file of this many bytes small enough (and not empty)?
    pub fn fits(&self, bytes: u64) -> bool {
        (1..=self.max_bytes).contains(&bytes)
    }
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
