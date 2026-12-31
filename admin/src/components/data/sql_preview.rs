//! The SQL a schema change would run, shown before it is applied (issue #4): one statement after the other, as text that can
//! be read and copied. The block scrolls inside itself, so it can be reached with the keyboard.

use crate::i18n::t;
use dioxus::prelude::*;

/// The statements as a script: each ends with a semicolon, one after the other.
pub fn script(sql: &[String]) -> String {
    sql.iter()
        .map(|s| format!("{s};"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[component]
pub fn SqlPreview(sql: Vec<String>) -> Element {
    let text = script(&sql);
    rsx! {
        div { class: "sql-preview", "data-testid": "sql-preview-box",
            div { class: "label", {t!("components-sql-preview-sql-that-will-run")} }
            pre { class: "code-block", tabindex: "0", "aria-label": t!("components-sql-preview-sql-that-will-run-2"), "data-testid": "sql-preview", "{text}" }
        }
    }
}

#[cfg(test)]
#[path = "sql_preview_tests.rs"]
mod tests;
