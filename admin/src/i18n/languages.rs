//! The languages of the admin (issue #21): one Fluent file for each in `admin/locales/<tag>.ftl`, found by the build script (adding a
//! language is adding a file). A file says its own name, its direction and its plural rule with three messages, `language-name` (in that language),
//! `language-direction` (`ltr` or `rtl`) and `language-plural` (a rule shape of `plural.rs`). A language that lacks a message shows the English one.

use super::bundle::Catalogue;
use super::key;
use std::collections::BTreeMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// One language of the admin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    /// `en`, `ar`, `pt-BR`.
    pub tag: String,
    /// Its name in its own language (`العربية`).
    pub name: String,
    /// It is written from right to left.
    pub rtl: bool,
}

fn catalogues() -> &'static BTreeMap<String, Catalogue> {
    static ALL: OnceLock<BTreeMap<String, Catalogue>> = OnceLock::new();
    ALL.get_or_init(|| {
        FILES
            .iter()
            .filter_map(|(tag, text)| Some((tag.to_string(), Catalogue::parse(text).ok()?)))
            .collect()
    })
}

/// The messages of a language, when the admin has it.
pub fn catalogue(tag: &str) -> Option<&'static Catalogue> {
    catalogues().get(tag)
}

/// Every language of the admin, in tag order.
pub fn all() -> Vec<Language> {
    catalogues()
        .iter()
        .map(|(tag, c)| Language {
            tag: tag.clone(),
            name: c.get(key!("language-name")).unwrap_or(tag).to_string(),
            rtl: c.get(key!("language-direction")) == Some("rtl"),
        })
        .collect()
}

/// Is the language written from right to left?
pub fn is_rtl(tag: &str) -> bool {
    catalogue(tag).is_some_and(|c| c.get(key!("language-direction")) == Some("rtl"))
}

/// The language of the admin that best fits what is wanted (a tag of a browser or an account, `ar-EG`): the tag itself, else its
/// language (`ar`), else English. Case does not matter.
pub fn negotiate(wanted: &str) -> String {
    let wanted = wanted.trim().replace('_', "-");
    let known = |t: &str| {
        catalogues()
            .keys()
            .find(|k| k.eq_ignore_ascii_case(t))
            .cloned()
    };
    let primary = wanted.split('-').next().unwrap_or("");
    known(&wanted)
        .or_else(|| known(primary))
        .unwrap_or_else(|| "en".to_string())
}

#[cfg(test)]
#[path = "languages_tests.rs"]
mod tests;
