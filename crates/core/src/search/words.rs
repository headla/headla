//! The `full_text` switch of a field (issue #293): a long text is also found by its words, in the search language of its collection
//! ([`super::language`]), through a full-text index. The switch is off by default, so a collection pays for the index only where it is
//! wanted, and only a type that may be found by its words ([`crate::FieldType::by_words`]) may have it on, on a field that is searched
//! and not hidden: the index of a field no search looks in would cost disk and write time for nothing, and a hidden field whose search a
//! person switched on is found by its letters only (issue #1008).

use crate::error::{ApiError, ApiResult};
use crate::model::Field;

/// May the `full_text` switch of `f` be on: its type is found by its words, its search is on and it is not hidden?
pub fn allowed(f: &Field) -> bool {
    f.field_type.by_words() && f.searchable && !f.hidden
}

/// The `full_text` switch of `f`: on only where it is [`allowed`]; refused under `full_text` otherwise.
pub fn check(f: &Field) -> ApiResult<()> {
    if f.full_text && !f.field_type.by_words() {
        return Err(ApiError::field(
            "full_text",
            format!(
                "A field of type {} is not searched by its words; only a long text is.",
                f.field_type.api_name()
            ),
        ));
    }
    if f.full_text && !allowed(f) {
        return Err(ApiError::field(
            "full_text",
            "Only a field that is searched and not hidden can be searched by its words.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::types;

    #[test]
    fn only_a_long_text_may_be_searched_by_its_words_and_the_switch_is_off_by_default() {
        let mut body = Field::new("body", types::text::TYPE);
        assert!(!body.full_text, "off until it is switched on");
        assert!(check(&body).is_ok());
        body.full_text = true;
        assert!(check(&body).is_ok());
        let mut title = Field::new("title", types::string::TYPE);
        title.full_text = true;
        let refused = check(&title).err().map(|e| e.field_errors());
        assert!(
            refused.is_some_and(|e| e.iter().any(|e| e.field == "full_text")),
            "a short text keeps its trigram index only"
        );
        // A long text no search looks in would pay for an index nobody uses (issue #1008).
        let mut unsearched = body.clone();
        unsearched.searchable = false;
        let mut hidden = body.clone();
        hidden.hidden = true;
        assert!(hidden.searchable, "hidden, with its search switched on");
        for f in [unsearched, hidden] {
            let refused = check(&f).err().map(|e| e.field_errors());
            assert!(
                refused.is_some_and(|e| e.iter().any(|e| e.field == "full_text")),
                "searchable {}, hidden {}",
                f.searchable,
                f.hidden
            );
        }
    }
}
