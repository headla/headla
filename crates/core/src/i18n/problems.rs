//! The title and the fixed message of a problem in the reader's language. A title is `problem-<code>` (every code has one in
//! every language); a fixed message is `problem-<code>-detail`. A message the server builds from names ("Collection "posts"
//! was not found.") has no key and stays English, as the error wrote it.

use super::{text, ENGLISH};
use crate::error::Wording;
use crate::ApiError;

/// The key of the title of the problem code `code`: `PERMISSION_DENIED` is `problem-permission-denied`.
pub fn title_key(code: &str) -> String {
    format!("problem-{}", code.to_ascii_lowercase().replace('_', "-"))
}

/// The title of the problem code `code` in language `tag`, else in English, else the English title of the code.
pub fn title(tag: &str, code: &str) -> &'static str {
    let key = title_key(code);
    super::message(tag, &key)
        .or_else(|| super::message(ENGLISH, &key))
        .unwrap_or("Problem")
}

/// The key of an error's fixed message and the values of its placeholders; None for a message built from names. The key is
/// made from the error's code and its wording (`ApiError::wording`), so no list of errors is kept here.
pub fn detail_key(e: &ApiError) -> Option<(String, Vec<(&'static str, String)>)> {
    let key = format!("{}-detail", title_key(e.code()));
    match e.wording() {
        Wording::Fixed => Some((key, vec![])),
        Wording::Minutes(minutes) => {
            let form = if minutes == 1 { "one" } else { "other" };
            Some((
                format!("{key}-{form}"),
                vec![("minutes", minutes.to_string())],
            ))
        }
        Wording::Built => None,
    }
}

/// The message of an error as language `tag` writes it: its fixed message in that language (else English), or the message
/// the error built, which has no translation. Never more than the error's public message says.
pub fn detail(tag: &str, e: &ApiError) -> String {
    detail_key(e)
        .and_then(|(key, args)| {
            let args: Vec<(&str, &str)> = args.iter().map(|(n, v)| (*n, v.as_str())).collect();
            text(tag, &key, &args)
        })
        .unwrap_or_else(|| e.public_message())
}
