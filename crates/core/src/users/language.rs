//! The language a person chose for the admin (issue #21): a language tag such as `en`, `ar` or `pt-BR`, or none (the admin then follows
//! the language of the browser). The core only checks that it is a tag; which languages the admin has is for the admin to say.

use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// The longest tag accepted.
pub const MOST_CHARS: usize = 35;

/// Is `tag` shaped like a language tag (RFC 5646): a language of two or three letters, then parts of two to eight letters or digits,
/// all joined by hyphens?
pub fn is_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or("");
    tag.len() <= MOST_CHARS
        && (2..=3).contains(&language.len())
        && language.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The language of a request: JSON null or an empty text is none (follow the browser), a tag is that language (as written), anything
/// else is a problem on `language`.
pub fn check(v: &Value) -> ApiResult<Option<String>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) if is_tag(s.trim()) => Ok(Some(s.trim().to_string())),
        _ => Err(ApiError::field(
            "language",
            "A language is a tag such as \"ar\" or \"pt-BR\", or null to follow the browser.",
        )),
    }
}

/// The `locale` parameter of a request (issue #292): a language tag (`en-US`), or none when it is empty; anything else is refused.
pub fn locale_asked(v: &str) -> ApiResult<Option<String>> {
    match v.trim() {
        "" => Ok(None),
        tag if is_tag(tag) => Ok(Some(tag.to_string())),
        _ => Err(ApiError::invalid_query(
            "\"locale\" is a language tag such as \"en-US\" or \"de\".",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn language_tags_are_read_and_nothing_else_is() {
        for ok in ["en", "ar", "pt-BR", "zh-Hant-TW", "haw"] {
            assert!(is_tag(ok), "{ok}");
        }
        for bad in [
            "",
            "e",
            "english",
            "EN",
            "ar_EG",
            "ar-",
            "-ar",
            "ar--EG",
            "ar-<b>",
            "x y",
            &"a".repeat(36),
        ] {
            assert!(!is_tag(bad), "{bad}");
        }
    }

    #[test]
    fn a_request_names_a_language_none_or_a_problem_on_the_field() {
        assert_eq!(check(&json!("ar")).unwrap(), Some("ar".to_string()));
        assert_eq!(check(&json!(" pt-BR ")).unwrap(), Some("pt-BR".to_string()));
        assert_eq!(check(&json!(null)).unwrap(), None);
        assert_eq!(check(&json!("")).unwrap(), None);
        for bad in [json!(4), json!(["ar"]), json!("<script>"), json!("ar_EG")] {
            let e = check(&bad).unwrap_err();
            assert!(
                e.to_string().contains("language") || matches!(e, ApiError::Invalid(_)),
                "{bad}"
            );
        }
    }
}
