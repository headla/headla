//! `/search`: the hits of a search in every collection the person may read, grouped by collection.

use crate::api::search_param;
use crate::api::typed::read;
use crate::app::state::AppState;
use headla_wire::search::Group;

/// The hits of `text`, at most `limit` of each collection (the server takes 1 to 20), best first. Nothing typed finds nothing.
pub async fn everywhere(st: AppState, text: &str, limit: usize) -> Result<Vec<Group>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    read(st, &format!("/search?limit={limit}{}", search_param(text))).await
}
