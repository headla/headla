//! Rendering a template: the stores give its text, every `{{name}}` is filled (a missing value is an error, never
//! an empty place), values are escaped in the HTML and kept to one line in the subject.

use super::store::{BuiltinStore, FileStore, TemplateStore};
use crate::MailError;
use headla_core::items::escape_html as escape;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A message ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub subject: String,
    pub text: String,
    pub html: String,
    /// The `Message-ID` header (RFC 5322 section 3.6.4); empty lets the mail library choose one.
    pub message_id: String,
}

/// The templates: the stores that hold their sources, asked in order (the folder of files first, then the
/// built-in texts).
#[derive(Debug, Clone)]
pub struct Templates {
    stores: Vec<Arc<dyn TemplateStore>>,
}

impl Default for Templates {
    /// The built-in templates only.
    fn default() -> Templates {
        Templates::new(None)
    }
}

/// Fill the `{{name}}` places of `source`; `clean` turns a value into what may stand there.
fn fill(
    source: &str,
    vars: &BTreeMap<String, String>,
    clean: impl Fn(&str) -> String,
) -> Result<String, MailError> {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| MailError::Template("a {{ is never closed".into()))?;
        let key = after[..end].trim();
        let value = vars
            .get(key)
            .ok_or_else(|| MailError::Template(format!("no value for {{{{{key}}}}}")))?;
        out.push_str(&clean(value));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Header text on one line.
fn one_line(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// A template or language name that is safe to use in a file name.
fn safe(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

impl Templates {
    /// The built-in templates, and a folder of files that may replace them.
    pub fn new(dir: Option<PathBuf>) -> Templates {
        let mut stores: Vec<Arc<dyn TemplateStore>> = vec![];
        if let Some(dir) = dir {
            stores.push(Arc::new(FileStore::new(dir)));
        }
        stores.push(Arc::new(BuiltinStore));
        Templates { stores }
    }

    /// The templates read from these stores, in this order.
    pub fn with_stores(stores: Vec<Arc<dyn TemplateStore>>) -> Templates {
        Templates { stores }
    }

    /// The source of a template: the first store that has it.
    fn source(&self, name: &str, lang: &str, ext: &str) -> Result<String, MailError> {
        if !safe(name) || !safe(lang) {
            return Err(MailError::Template(format!(
                "\"{name}\" is not a template name"
            )));
        }
        self.stores
            .iter()
            .find_map(|store| store.find(name, lang, ext))
            .ok_or_else(|| MailError::Template(format!("there is no template \"{name}\"")))
    }

    /// Render `name` in `lang` with `vars`. Every `{{name}}` needs a value; values
    /// are escaped in the HTML and kept to one line in the subject.
    pub fn render(
        &self,
        name: &str,
        lang: &str,
        vars: &BTreeMap<String, String>,
    ) -> Result<Rendered, MailError> {
        let text_source = self.source(name, lang, "txt")?;
        let (subject, body) = text_source
            .split_once('\n')
            .and_then(|(first, rest)| Some((first.strip_prefix("Subject:")?.trim(), rest)))
            .ok_or_else(|| {
                MailError::Template(format!("{name}.txt must start with \"Subject: …\""))
            })?;
        let html = fill(&self.source(name, lang, "html")?, vars, escape)?;
        Ok(Rendered {
            subject: one_line(&fill(subject, vars, one_line)?),
            text: fill(body.trim_start_matches('\n'), vars, str::to_string)?,
            html,
            message_id: String::new(),
        })
    }
}
