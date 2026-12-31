//! `rights=update,delete` on the read of one item (issue #555): the answer says, beside the item, whether the caller may change and
//! delete it. The row policies of the item decide (`ItemService::may`), so a person who may read an item and not change it is told so
//! before a save is refused. A right that is not asked for costs nothing and is left out.

use crate::http::error::ApiResult;
use crate::http::state::AppState;
use headla_core::{ApiError, Caller, Key};
use headla_wire::items::ItemRights;

/// The rights asked for with `rights` (a list of `update` and `delete`); none when the parameter is not there. Anything else is a bad query.
pub fn asked(pairs: &[(String, String)]) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for (_, v) in pairs.iter().filter(|(k, _)| k == "rights") {
        for one in v.split(',').map(str::trim).filter(|x| !x.is_empty()) {
            if !matches!(one, "update" | "delete") {
                return Err(ApiError::invalid_query(
                    "\"rights\" is a list of \"update\" and \"delete\".",
                )
                .into());
            }
            if !out.iter().any(|x| x == one) {
                out.push(one.to_string());
            }
        }
    }
    Ok(out)
}

/// The rights of `caller` on the item `id` of `coll`, for the ones asked.
pub async fn of(
    s: &AppState,
    coll: &str,
    id: Key,
    asked: &[String],
    caller: &Caller,
) -> ApiResult<ItemRights> {
    let mut out = ItemRights::default();
    for privilege in asked {
        let may = Some(s.services.items.may(coll, id, privilege, caller).await?);
        if privilege == "update" {
            out.update = may;
        } else {
            out.delete = may;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::asked;
    use crate::http::extract::pairs;

    // The closest test is `query_strings_are_decoded_in_order` (`http/extract/query.rs`); it cannot be extended, because it knows the
    // decoding of a query string and not the parameters of one route.
    #[test]
    fn the_rights_asked_are_a_list_of_update_and_delete() {
        assert!(asked(&pairs("fields=*")).unwrap().is_empty());
        let both = asked(&pairs("rights=update,+delete,update")).unwrap();
        assert_eq!(both, vec!["update", "delete"]);
        assert!(asked(&pairs("rights=update,publish")).is_err());
    }
}
