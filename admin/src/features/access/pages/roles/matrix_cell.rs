//! The name of a row of the Access table.

use crate::app::state::built_in_title;

/// The row's name as the grid shows it: a collection's title, or the system area's.
pub fn row_title(resource: &str, system: &str) -> String {
    if system.is_empty() {
        built_in_title(resource)
    } else {
        system.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_titles() {
        assert_eq!(row_title("site_settings", ""), "Site settings");
        assert_eq!(row_title("headla:users", "Users"), "Users");
        // Headla's own `files` collection follows the language, here and in the sidebar (issue #995).
        crate::i18n::set_language("ar");
        assert_eq!(row_title("files", ""), "الملفات");
        crate::i18n::set_language("en");
        assert_eq!(row_title("files", ""), "Files");
    }
}
