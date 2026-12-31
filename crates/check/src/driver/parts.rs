//! A layout the page reports as one text of parts joined by `|` (issue #530): a part read as a whole number, so the steps that
//! measure a layout this way do not each write the reading out.

/// The part `i` of `parts` as a whole number, or `missing` when there is no such part or it is not a whole number.
pub fn number_at(parts: &[&str], i: usize, missing: i64) -> i64 {
    parts
        .get(i)
        .and_then(|p| p.parse::<i64>().ok())
        .unwrap_or(missing)
}

#[cfg(test)]
mod tests {
    use super::number_at;

    #[test]
    fn a_part_is_read_as_a_number_and_a_missing_or_wrong_part_gives_the_fallback() {
        let parts: Vec<&str> = "0|42|-3|navy".split('|').collect();
        assert_eq!(number_at(&parts, 1, -1), 42);
        assert_eq!(number_at(&parts, 2, 999), -3);
        assert_eq!(number_at(&parts, 3, -1), -1, "not a number");
        assert_eq!(number_at(&parts, 9, 999), 999, "no such part");
    }
}
