//! The look of a collection: the checks of its icon and its colour, shared by a change (`patch`), a new collection and an import.

use headla_core::*;

/// A Lucide icon name: lowercase letters, digits and dashes (or empty).
pub fn check_icon(icon: &str) -> ApiResult<()> {
    let ok = icon.len() <= 64
        && icon
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(ApiError::invalid_payload(
            "An icon is a Lucide icon name such as \"file-text\".",
        ))
    }
}

/// A colour as `#rrggbb` (or empty).
pub fn check_color(color: &str) -> ApiResult<()> {
    let ok = color.is_empty()
        || (color.len() == 7
            && color.starts_with('#')
            && color[1..].chars().all(|c| c.is_ascii_hexdigit()));
    if ok {
        Ok(())
    } else {
        Err(ApiError::invalid_payload(
            "A colour is written as #rrggbb, for example #0E9F8E.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_and_colours_are_checked() {
        assert!(check_icon("file-text").is_ok());
        assert!(check_icon("").is_ok(), "empty means the default icon");
        assert!(check_icon("File Text").is_err());
        assert!(
            check_icon("📄").is_err(),
            "old emoji icons are not Lucide names"
        );
        assert!(check_icon(&"a".repeat(65)).is_err());
        assert!(check_color("#0E9F8E").is_ok());
        assert!(check_color("#0e9f8e").is_ok());
        assert!(check_color("").is_ok());
        assert!(check_color("teal").is_err());
        assert!(check_color("#0E9F8").is_err());
        assert!(check_color("#GGGGGG").is_err());
    }
}
