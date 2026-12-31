//! What the custom theme editor shows for each colour: its name, its value and the contrast pairs it fails, in words. Pure, so the
//! marks on the colours are tested without a browser.

use headla_core::users::theme::{CustomTheme, NAMES};

/// One colour of the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub label: &'static str,
    pub value: String,
    /// The pairs this colour is part of that fail, each as `what is 2.10:1 and needs 4.5:1.` (at most two).
    pub problems: Vec<String>,
}

/// The eight colours of the theme in the order of the editor, each with the pairs it fails.
pub fn rows(theme: &CustomTheme) -> Vec<Row> {
    let failing = theme.failures();
    NAMES
        .iter()
        .map(|(name, label)| {
            let mut problems: Vec<String> = failing
                .iter()
                .filter(|(_, who)| who.contains(name))
                .map(|(f, _)| f.message())
                .collect();
            problems.dedup();
            problems.truncate(2);
            Row {
                name,
                label,
                value: theme.colours.get(*name).cloned().unwrap_or_default(),
                problems,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
