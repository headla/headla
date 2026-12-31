//! The formats of an export (issue #525): one module per format in this folder, each with `pub static ENTRY` of a type that
//! implements [`ExportFormat`]; the list is generated from the folder (`headla-registry-build`), so a new format is a new
//! file here and edits no existing one. The id is the `format=` of `GET /export/{collection}`.

use super::Column;
use headla_core::{Entry, Registry};
use serde_json::Value;
use std::sync::OnceLock;

/// How the rows of an export are written: a head, the rows a batch at a time, a foot.
pub trait ExportFormat: Entry {
    /// The `Content-Type` of the answer.
    fn media_type(&self) -> &'static str;

    /// The extension of the file name the answer suggests.
    fn extension(&self) -> &'static str;

    /// What comes before the first row (the header line of a CSV).
    fn head(&self, columns: &[Column]) -> String;

    /// A batch of rows (items as the list answers them, with the fields of `columns`).
    fn rows(&self, columns: &[Column], items: &[Value]) -> String;

    /// What comes after the last row.
    fn foot(&self) -> String {
        String::new()
    }
}

include!(concat!(env!("OUT_DIR"), "/export_formats.rs"));

/// The built-in formats, as a registry of their own.
pub fn builtin() -> Registry<dyn ExportFormat> {
    Registry::new(entries())
}

/// The built-in formats as one shared value.
pub fn shared() -> &'static Registry<dyn ExportFormat> {
    static SHARED: OnceLock<Registry<dyn ExportFormat>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}
