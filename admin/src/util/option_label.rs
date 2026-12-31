//! The words of an option of a relation.

/// What an option of a relation says: the name, and the key only when another item has the same name.
pub fn option_label(label: &str, id: &str, all: &[String]) -> String {
    if all.iter().filter(|l| l.as_str() == label).count() > 1 {
        format!("{label} (#{id})")
    } else {
        label.to_string()
    }
}
