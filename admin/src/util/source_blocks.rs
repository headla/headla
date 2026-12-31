//! For tests that read a source file: the whole element block (`div { ... }`, all its lines) that holds a marker, so a rule
//! about an element's attributes is not defeated by a line break.

/// The text before the first `#[cfg(test)]`: what ships.
pub fn shipped(source: &str) -> &str {
    &source[..source.find("#[cfg(test)]").unwrap_or(source.len())]
}

/// The element blocks of `source` (from its `{` to the matching `}`) that hold `marker` as the element's own innermost block.
pub fn blocks_with(source: &str, marker: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut found = Vec::new();
    for (at, _) in source.match_indices(marker) {
        let (mut depth, mut start) = (0usize, None);
        for i in (0..at).rev() {
            match bytes[i] {
                b'}' => depth += 1,
                b'{' if depth == 0 => {
                    start = Some(i);
                    break;
                }
                b'{' => depth -= 1,
                _ => {}
            }
        }
        let Some(start) = start else { continue };
        let mut depth = 0usize;
        for (i, b) in bytes.iter().enumerate().skip(start) {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        found.push(source[start..=i].to_string());
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    found
}

/// The blocks that hold `marker` and also say something to a screen reader on their own (`aria-live` or `role: "alert"`).
pub fn with_own_live_region(source: &str, marker: &str) -> Vec<String> {
    blocks_with(shipped(source), marker)
        .into_iter()
        .filter(|b| b.contains("aria-live") || b.contains("role: \"alert\""))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // New: no test reads a block over lines; the closest is `the_field_error_has_no_live_region_of_its_own` (fields.rs), which read single lines.
    #[test]
    fn a_live_region_on_the_next_line_of_the_element_is_found() {
        let one = "div { class: \"error-text\", role: \"alert\", \"x\" }";
        let two =
            "div {\n    class: \"error-text\",\n    \"aria-live\": \"assertive\",\n    \"x\"\n}";
        let quiet = "div { class: \"error-text\", \"x\" }\ndiv { role: \"alert\" }";
        assert_eq!(with_own_live_region(one, "error-text").len(), 1);
        assert_eq!(with_own_live_region(two, "error-text").len(), 1);
        assert!(with_own_live_region(quiet, "error-text").is_empty());
    }
}
