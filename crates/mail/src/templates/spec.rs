//! A built-in email template: its id, the variables it uses (all must be given when it is rendered) and its
//! English texts. One module per template in `builtin/`, each with `pub static ENTRY`.

use headla_core::Entry;

/// A template that ships with Headla.
pub trait TemplateSpec: Entry {
    /// The variables the template uses, as `{{name}}` in its texts.
    fn variables(&self) -> &'static [&'static str];

    /// The built-in text for the file extension (`txt`, whose first line is `Subject: …`, or `html`). Only
    /// English is built in: a folder of files or, later, the database holds the other languages, and a
    /// language without a text of its own gets this one.
    fn builtin(&self, ext: &str) -> Option<&'static str>;
}

/// The entry of a template: `template!(id, order, [variables], text, html)`, where `text` and `html` are
/// `include_str!` of the files of the template folder.
macro_rules! template {
    ($id:literal, $order:literal, [$($var:literal),*], $txt:expr, $html:expr) => {
        /// The template.
        #[derive(Debug)]
        pub struct Template;

        pub static ENTRY: Template = Template;

        impl headla_core::Entry for Template {
            fn id(&self) -> &'static str {
                $id
            }

            fn order(&self) -> u16 {
                $order
            }
        }

        impl $crate::templates::TemplateSpec for Template {
            fn variables(&self) -> &'static [&'static str] {
                &[$($var),*]
            }

            fn builtin(&self, ext: &str) -> Option<&'static str> {
                match ext {
                    "txt" => Some($txt),
                    "html" => Some($html),
                    _ => None,
                }
            }
        }
    };
}

pub(crate) use template;
