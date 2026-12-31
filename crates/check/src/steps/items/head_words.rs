//! The words the item head must show in each language, read from the catalogues of the admin (`admin/locales/<tag>.ftl`), so a step compares
//! the page with the translation itself and a new language is measured without a line here (issue #1023).

use std::path::Path;

/// What the head says in one language.
pub(super) struct Words {
    pub tag: String,
    /// The tooltip of a Save that has nothing to save.
    pub nothing_to_save: String,
    /// Every text of the state chip, each plural form with a count of two digits.
    pub chip: Vec<Said>,
}

/// One text of the chip, and the word it draws where there is no room for the text.
#[derive(Debug, PartialEq)]
pub(super) struct Said {
    pub text: String,
    pub short: String,
}

/// The texts of the message `key`: its one text, or the text of each of its plural forms, with 99 for the count.
fn texts(catalogue: &str, key: &str) -> Vec<String> {
    let mut lines = catalogue.lines().skip_while(|l| l.split_once('=').is_none_or(|(k, _)| k.trim_end() != key));
    let Some((_, first)) = lines.next().and_then(|l| l.split_once('=')) else {
        return vec![];
    };
    let said = |text: &str| text.trim().replace("{ $count }", "99");
    if !first.trim_end().ends_with("->") {
        return vec![said(first)];
    }
    lines.take_while(|l| l.trim() != "}").filter_map(|l| l.split_once(']')).map(|(_, text)| said(text)).collect()
}

/// The words of one catalogue; a message that is missing is a fault that names the language and the key.
fn words(tag: &str, catalogue: &str) -> Result<Words, String> {
    let all = |key: &str| match texts(catalogue, key) {
        none if none.is_empty() => Err(format!("admin/locales/{tag}.ftl has no text for `{key}`")),
        some => Ok(some),
    };
    let (saved, waits) = (all("items-item-state-saved")?.concat(), all("items-item-state-unsaved")?.concat());
    let mut chip = vec![Said { text: saved.clone(), short: saved }];
    for text in all("items-item-state-new")?.into_iter().chain(all("items-item-unsaved")?) {
        chip.push(Said { text, short: waits.clone() });
    }
    Ok(Words { tag: tag.into(), nothing_to_save: all("common-nothing-to-save")?.concat(), chip })
}

/// The words of every language of the admin, by tag.
pub(super) fn languages() -> Result<Vec<Words>, String> {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../admin/locales");
    let read = |path: &Path| std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()));
    let mut found = vec![];
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?.flatten() {
        let path = entry.path();
        if let (Some("ftl"), Some(tag)) = (path.extension().and_then(|e| e.to_str()), path.file_stem().and_then(|s| s.to_str())) {
            found.push(words(tag, &read(&path)?)?);
        }
    }
    found.sort_by(|a, b| a.tag.cmp(&b.tag));
    Ok(found)
}

// The closest tests are the ones of `crates/arch/tests/messages.rs`, which read the keys of the same files but never their texts.
#[cfg(test)]
mod tests {
    use super::*;

    const SOME: &str = "items-item-state-saved = Saved\nitems-item-state-new = Not saved yet\nitems-item-state-unsaved = Unsaved\nitems-item-unsaved = { $count ->\n        [one] 1 unsaved change\n       *[other] { $count } unsaved changes\n    }\nnext = Next\n";

    #[test]
    fn a_message_gives_its_text_and_each_plural_form() {
        assert_eq!(texts(SOME, "next"), ["Next"]);
        assert_eq!(texts(SOME, "items-item-unsaved"), ["1 unsaved change", "99 unsaved changes"]);
        assert_eq!(texts(SOME, "items-item"), Vec::<String>::new(), "a part of a key is not the key");
    }

    #[test]
    fn a_language_without_the_tooltip_is_a_fault_that_names_it() {
        let err = words("ar", SOME).err().unwrap_or_default();
        assert_eq!(err, "admin/locales/ar.ftl has no text for `common-nothing-to-save`");
        let whole = words("en", &format!("{SOME}common-nothing-to-save = Nothing to save\n")).unwrap();
        assert_eq!((whole.nothing_to_save.as_str(), whole.chip.len()), ("Nothing to save", 4));
        assert_eq!(whole.chip[0], Said { text: "Saved".into(), short: "Saved".into() });
        assert_eq!(whole.chip[3], Said { text: "99 unsaved changes".into(), short: "Unsaved".into() });
    }

    #[test]
    fn every_language_of_the_admin_has_the_words_of_the_head() {
        let tags: Vec<String> = languages().unwrap().into_iter().map(|w| w.tag).collect();
        assert!(["ar", "en"].iter().all(|t| tags.iter().any(|x| x == t)), "{tags:?}");
    }
}
