//! The message catalogue: the text of the admin by key, read from a Fluent file (`admin/locales/en.ftl`,
//! English is the source). Only the part of the Fluent syntax the admin uses is read: `key = text`, a text
//! that goes on in indented lines, `#` comments and `{ $name }` placeholders. A key that is not in the
//! catalogue is written as the key itself, so a gap is seen at once (and a test rules it out).

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The English source of the admin text.
const ENGLISH: &str = include_str!("../../locales/en.ftl");

/// The messages of one language by key.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Catalogue {
    messages: BTreeMap<String, String>,
}

/// Is `key` a message key: lowercase words with digits, joined by hyphens (`auth-login-title`)?
fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Catalogue {
    /// Read a Fluent file; the error names the line that is wrong.
    pub fn parse(text: &str) -> Result<Catalogue, String> {
        let mut messages: BTreeMap<String, String> = BTreeMap::new();
        let mut last: Option<String> = None;
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                last = None;
            } else if line.starts_with([' ', '\t']) {
                let key = last
                    .as_ref()
                    .ok_or(format!("line {}: text without a key", n + 1))?;
                if let Some(value) = messages.get_mut(key) {
                    value.push('\n');
                    value.push_str(line.trim());
                }
            } else {
                let (key, value) = line
                    .split_once('=')
                    .ok_or(format!("line {}: no `=`", n + 1))?;
                let key = key.trim();
                if !is_key(key) {
                    return Err(format!("line {}: `{key}` is not a key", n + 1));
                }
                if messages
                    .insert(key.to_string(), value.trim().to_string())
                    .is_some()
                {
                    return Err(format!("line {}: `{key}` is there twice", n + 1));
                }
                last = Some(key.to_string());
            }
        }
        Ok(Catalogue { messages })
    }

    /// The text of a message, as it is written (with its placeholders).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.messages.get(key).map(String::as_str)
    }

    /// Every key, in order.
    #[cfg(test)]
    pub fn keys(&self) -> Vec<&str> {
        self.messages.keys().map(String::as_str).collect()
    }

    /// The message with each `{ $name }` replaced by the value given for `name`; a placeholder without a
    /// value stays as it is. A key that is not in the catalogue gives the key.
    #[cfg(test)]
    pub fn format(&self, key: &str, args: &[(&str, &str)]) -> String {
        self.format_in("en", key, args)
    }

    /// Like `format`, in the language `tag`: a `{ $count -> [one] … *[other] … }` selector takes the plural form of that
    /// language for the number given for `count`, else its default (`*`) form.
    pub fn format_in(&self, tag: &str, key: &str, args: &[(&str, &str)]) -> String {
        let Some(text) = self.get(key) else {
            return key.to_string();
        };
        let mut out = select(text, tag, args);
        for (name, value) in args {
            for form in [format!("{{ ${name} }}"), format!("{{${name}}}")] {
                out = out.replace(&form, value);
            }
        }
        // Fluent's way to write a brace that is text: `{ "{" }` and `{ "}" }`.
        out.replace("{ \"{\" }", "{").replace("{ \"}\" }", "}")
    }
}

/// The variant a selector line writes: `[one] text` or `*[other] text` as (is default, category, text).
fn variant(line: &str) -> Option<(bool, &str, &str)> {
    let (default, rest) = match line.strip_prefix('*') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let (category, text) = rest.strip_prefix('[')?.split_once(']')?;
    Some((default, category, text.trim()))
}

/// The text of a message with each selector (`{ $name ->` lines up to a `}` line) replaced by its variant.
fn select(text: &str, tag: &str, args: &[(&str, &str)]) -> String {
    if !text.contains("->") {
        return text.to_string();
    }
    let mut out = String::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((before, name)) = line
            .trim_end()
            .strip_suffix("->")
            .and_then(|head| head.rsplit_once("{ $"))
        else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let number = args
            .iter()
            .find(|(n, _)| *n == name.trim())
            .and_then(|(_, v)| v.parse::<u64>().ok());
        let wanted = number.map(|n| super::plural::category(tag, n));
        let (mut chosen, mut fallback) = (None, None);
        let mut after = "";
        for line in lines.by_ref() {
            if let Some(rest) = line.trim_start().strip_prefix('}') {
                after = rest;
                break;
            }
            if let Some((default, category, text)) = variant(line) {
                let exact = number.map(|n| n.to_string());
                if Some(category) == wanted || Some(category) == exact.as_deref() {
                    chosen = chosen.or(Some(text));
                }
                if default {
                    fallback = Some(text);
                }
            }
        }
        out.push_str(before);
        out.push_str(chosen.or(fallback).unwrap_or_default());
        out.push_str(after);
        out.push('\n');
    }
    out.trim().to_string()
}

/// The English catalogue of the admin, read once.
pub fn english() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| Catalogue::parse(ENGLISH).unwrap_or_default())
}

#[cfg(test)]
#[path = "bundle_tests.rs"]
mod tests;
