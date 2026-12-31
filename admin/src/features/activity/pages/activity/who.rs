//! The people and API tokens that name the entries of a list: loaded the same way for every list of entries, so an entry reads the same
//! on the Activity page, on a person's tab and in an item's history.

use super::rows;
use crate::app::state::AppState;
use crate::features::auth::api as auth_api;
use crate::features::users::api as users_api;
use headla_wire::activity::Entry;
use headla_wire::tokens::ApiToken;
use headla_wire::users::User;

/// The people, and the API tokens when an entry names one. What the person may not read is not asked for (issue #1574): the people
/// are then None, and an entry says "Unknown person" and not that somebody was deleted; a token shows its id.
pub async fn named_by(st: AppState, entries: &[Entry]) -> (Option<Vec<User>>, Vec<ApiToken>) {
    let users = users_api::known(st).await;
    let tokens = if rows::names_tokens(entries) {
        auth_api::tokens::to_name(st).await
    } else {
        vec![]
    };
    (users, tokens)
}

#[cfg(test)]
#[path = "who_tests.rs"]
mod tests;
