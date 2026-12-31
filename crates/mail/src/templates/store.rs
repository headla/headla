//! Where the source of a template comes from. A [`TemplateStore`] answers for a template name, a language and a
//! file extension; [`Templates`](super::Templates) asks its stores in order and takes the first answer: the
//! files of the operator's folder, then the built-in texts. A store that reads the database (custom templates
//! per language) is a third one in front.

use super::builtin;
use std::path::PathBuf;

/// A place that may hold the source of a template.
pub trait TemplateStore: Send + Sync + std::fmt::Debug {
    /// The text of template `name` in language `lang` with extension `ext`, when this store has one.
    fn find(&self, name: &str, lang: &str, ext: &str) -> Option<String>;
}

/// A folder of files: `invite.de.txt` for a language, `invite.txt` for every language.
#[derive(Debug, Clone)]
pub struct FileStore {
    dir: PathBuf,
}

impl FileStore {
    pub fn new(dir: PathBuf) -> FileStore {
        FileStore { dir }
    }
}

impl TemplateStore for FileStore {
    fn find(&self, name: &str, lang: &str, ext: &str) -> Option<String> {
        [format!("{name}.{lang}.{ext}"), format!("{name}.{ext}")]
            .into_iter()
            .find_map(|file| std::fs::read_to_string(self.dir.join(file)).ok())
    }
}

/// The texts built into Headla (the registry of `builtin/`): English, for every language.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuiltinStore;

impl TemplateStore for BuiltinStore {
    fn find(&self, name: &str, _lang: &str, ext: &str) -> Option<String> {
        builtin::shared()
            .get(name)
            .and_then(|t| t.builtin(ext))
            .map(String::from)
    }
}
