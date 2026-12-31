//! The rule every name in access control follows (issue #1953): a role, an access policy and a row policy.

use crate::error::{ApiError, ApiResult};
use crate::model::MAX_LABEL_LEN;

/// `name` trimmed. Refused with `needed` when nothing is left, and at the field `name` when it has more than [`MAX_LABEL_LEN`]
/// characters. A name that is stored already may be longer: the caller keeps it without this check when it is sent unchanged.
pub fn check_access_name(name: &str, needed: ApiError) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(needed);
    }
    if name.chars().count() > MAX_LABEL_LEN {
        return Err(ApiError::field(
            "name",
            format!("The name can have at most {MAX_LABEL_LEN} characters."),
        ));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The closest test is `names_are_trimmed_and_limited` of `auth/api_tokens.rs`: another rule, with another limit.
    #[test]
    fn a_name_is_trimmed_given_and_at_most_100_characters() {
        let needed = || ApiError::invalid_payload("A role needs a name.");
        let checked = |name: &str| check_access_name(name, needed());
        assert_eq!(checked(" Editor "), Ok("Editor".to_string()));
        assert_eq!(checked(""), Err(needed()));
        assert_eq!(checked(" \t"), Err(needed()));
        let longest = "é".repeat(100);
        assert_eq!(checked(&format!(" {longest} ")), Ok(longest));
        let refused = ApiError::field("name", "The name can have at most 100 characters.");
        assert_eq!(checked(&"é".repeat(101)), Err(refused));
    }
}
