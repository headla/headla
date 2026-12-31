//! The checks one project setting has to pass, each answering with the field and
//! what is wrong. Used by `SettingsPatch::apply`.

use super::{MAX_NAME_LEN, MAX_PICTURE_URL_LEN, PASSWORD_LEN_RANGE};
use crate::error::FieldError;

pub(crate) fn bad(field: &str, message: &str) -> FieldError {
    FieldError::new(field, message)
}

/// Take a checked value, or remember what is wrong with it.
pub(crate) fn keep<T>(slot: &mut T, checked: Result<T, FieldError>, errors: &mut Vec<FieldError>) {
    match checked {
        Ok(v) => *slot = v,
        Err(e) => errors.push(e),
    }
}

pub(crate) fn check_name(name: &str) -> Result<String, FieldError> {
    let name = name.trim();
    if name.is_empty() {
        Err(bad("project_name", "A project needs a name."))
    } else if name.chars().count() > MAX_NAME_LEN {
        Err(bad(
            "project_name",
            &format!("The name can have at most {MAX_NAME_LEN} characters."),
        ))
    } else {
        Ok(name.to_string())
    }
}

pub(crate) fn check_language(code: &str) -> Result<String, FieldError> {
    if valid_language(code) {
        Ok(code.to_string())
    } else {
        Err(bad(
            "default_language",
            "Use a language code such as en or pt-BR.",
        ))
    }
}

/// The default time zone: none, or a zone kept by its one name (issue #109).
pub(crate) fn check_zone(zone: Option<&str>) -> Result<Option<String>, FieldError> {
    let v = zone.map_or(serde_json::Value::Null, serde_json::Value::from);
    crate::users::time_zone::check_named(&v, "default_time_zone").map_err(|_| {
        bad(
            "default_time_zone",
            "Choose a time zone such as Europe/Berlin.",
        )
    })
}

pub(crate) fn check_picture_field(url: Option<&str>) -> Result<Option<String>, FieldError> {
    check_picture(url).map_err(|m| bad("signin_image_url", &m))
}

pub(crate) fn check_side(side: &str) -> Result<String, FieldError> {
    if side == "left" || side == "right" {
        Ok(side.to_string())
    } else {
        Err(bad("signin_image_side", "Must be left or right."))
    }
}

pub(crate) fn check_length(n: u32) -> Result<u32, FieldError> {
    if PASSWORD_LEN_RANGE.contains(&n) {
        Ok(n)
    } else {
        Err(bad("password_min_length", "Must be between 15 and 128."))
    }
}

/// A language code: two or three lowercase letters, optionally `-` and two capitals.
pub fn valid_language(code: &str) -> bool {
    let (lang, region) = match code.split_once('-') {
        Some((l, r)) => (l, Some(r)),
        None => (code, None),
    };
    let lang_ok = (2..=3).contains(&lang.len()) && lang.bytes().all(|b| b.is_ascii_lowercase());
    let region_ok =
        region.is_none_or(|r| r.len() == 2 && r.bytes().all(|b| b.is_ascii_uppercase()));
    lang_ok && region_ok
}

/// The picture: None (Headla's artwork), an http(s) address or a path on this
/// server. Returns the trimmed address, or what is wrong with it.
pub fn check_picture(url: Option<&str>) -> Result<Option<String>, String> {
    let Some(raw) = url.map(str::trim).filter(|u| !u.is_empty()) else {
        return Ok(None);
    };
    let lower = raw.to_ascii_lowercase();
    let shape_ok = lower.starts_with("https://")
        || lower.starts_with("http://")
        || (raw.starts_with('/') && !raw.starts_with("//"));
    let bad_char = raw
        .chars()
        .any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>');
    if !shape_ok || raw.len() > MAX_PICTURE_URL_LEN || bad_char {
        return Err(
            "The picture must be an http(s) address or a path on this server starting with /."
                .into(),
        );
    }
    Ok(Some(raw.to_string()))
}
