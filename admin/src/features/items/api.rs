//! `/items/:collection`: read and write items. The items of a system collection (the files a relation points at) are read through its own
//! route, because `/items` refuses it (issue #1378).

use crate::api::enc;
use crate::api::typed::{
    ask, ask_refused, ask_refused_beside, bare, read, read_counted, send_only_refused, send_refused,
};
use crate::api::Refused;
use crate::app::state::AppState;
use crate::features::items::pages::key_of;
use headla_core::model::system::{must_be_renamed, system_route};
use headla_core::Key;
use headla_wire::answer::Count;
use headla_wire::items::{CountRow, Item, ItemRights};
use serde_json::{json, Value};

/// Where the items of `coll` are read and written.
fn at(coll: &str) -> String {
    match system_route(coll) {
        // Under a reserved name of a collection the project made, Headla's own route answers with something else (issue #1470).
        Some(route) if !must_be_renamed(coll) => route.to_string(),
        _ => format!("/items/{coll}"),
    }
}

/// One page of items with the counts the answer carries.
pub async fn page(st: AppState, coll: &str, query: &str) -> Result<(Vec<Item>, Count), String> {
    read_counted(st, &format!("{}?{query}", at(coll))).await
}

/// Up to `limit` items sorted by id (choices for a relation field).
pub async fn options(st: AppState, coll: &str, limit: u64) -> Result<Vec<Item>, String> {
    read(st, &format!("{}?limit={limit}&sort=id", at(coll))).await
}

/// The most keys one request names: the longest keys, a hundred of them, take a quarter of the longest address the server reads (issue #1861).
const KEYS_AT_ONCE: usize = 100;

/// The addresses that read the items of `coll` with these keys, together.
fn addresses(coll: &str, keys: &[String]) -> Vec<String> {
    let part = |keys: &[String]| {
        let filter = enc(&json!({ "id": { "_in": keys } }).to_string());
        let limit = keys.len();
        format!("{}?limit={limit}&sort=id&filter={filter}", at(coll))
    };
    keys.chunks(KEYS_AT_ONCE).map(part).collect()
}

/// The items with these keys, those the person may read (the labels of linked items that [`options`] did not reach, issue #1121).
pub async fn by_keys(st: AppState, coll: &str, keys: &[String]) -> Result<Vec<Item>, String> {
    let mut found = vec![];
    for address in addresses(coll, keys) {
        let part: Vec<Item> = read(st, &address).await?;
        found.extend(part);
    }
    Ok(found)
}

/// How many items a collection holds.
pub async fn count(st: AppState, coll: &str) -> Result<i64, String> {
    let rows: Vec<CountRow> = read(st, &format!("{}?aggregate[count]=*", at(coll))).await?;
    rows.first()
        .map(|r| r.count)
        .ok_or_else(|| "no count".to_string())
}

/// One item, or the item of a single-item collection (`id` None).
pub async fn one(st: AppState, coll: &str, id: Option<Key>) -> Result<Item, String> {
    let path = match id {
        Some(i) => format!("{}/{i}", at(coll)),
        None => at(coll),
    };
    ask(st, "GET", &path).await
}

/// One item for its form: every field, and the keys of the items a field that holds many items links to (`many`), with what the row
/// policies of the item let the person do with it (issue #555). The one item of a single-item collection (`id` None) is found without
/// its key, so its rights are read once the key is known (issue #1554); one that was never saved has no key and no rights of its own.
pub async fn one_for_form(
    st: AppState,
    coll: &str,
    id: Option<Key>,
    many: &[String],
) -> Result<(Item, ItemRights), Refused> {
    let mut fields = vec!["*".to_string()];
    fields.extend(many.iter().cloned());
    let fields = enc(&fields.join(","));
    if let Some(i) = id {
        return with_rights(st, coll, i, &fields).await;
    }
    let item: Item = ask_refused(st, &format!("{}?fields={fields}", at(coll))).await?;
    let rights = match key_of(&item) {
        Some(i) => with_rights(st, coll, i, "id").await?.1,
        None => ItemRights::default(),
    };
    Ok((item, rights))
}

/// What the row policies of the item let the person do with it now (`id` None: the one item of a single-item collection).
pub async fn rights(st: AppState, coll: &str, id: Option<Key>) -> Result<ItemRights, Refused> {
    let (_, rights) = match id {
        Some(i) => with_rights(st, coll, i, "id").await?,
        None => one_for_form(st, coll, None, &[]).await?,
    };
    Ok(rights)
}

/// The `fields` (a list, encoded) of the item `id`, and whether the person may change and delete it.
async fn with_rights(
    st: AppState,
    coll: &str,
    id: Key,
    fields: &str,
) -> Result<(Item, ItemRights), Refused> {
    let path = format!("{}/{id}?fields={fields}&rights=update,delete", at(coll));
    ask_refused_beside(st, &path, "rights").await
}

/// Create (`id` None) or change an item; single-item collections are patched as a whole. The key of the item that was made (None when
/// an item was changed).
pub async fn save(
    st: AppState,
    coll: &str,
    id: Option<Key>,
    single: bool,
    body: &Item,
) -> Result<Option<Key>, Refused> {
    match (single, id) {
        (true, _) => send_only_refused(st, "PATCH", &at(coll), body)
            .await
            .map(|_| None),
        (false, Some(i)) => send_only_refused(st, "PATCH", &format!("{}/{i}", at(coll)), body)
            .await
            .map(|_| None),
        (false, None) => {
            let made: Item = send_refused(st, "POST", &at(coll), body).await?;
            Ok(made.id().and_then(|k| Key::read(&k)))
        }
    }
}

pub async fn remove(st: AppState, coll: &str, id: Key) -> Result<(), String> {
    bare(st, "DELETE", &format!("{}/{id}", at(coll))).await
}

/// `fields`, `limit`, `page`, `meta`, `search` (with the locale of the browser), `sort` and `filter` as a query string. The filter is a document of the filter
/// language (its keys are the names of the collection's fields).
pub fn query(
    fields: &[String],
    size: usize,
    page: usize,
    search: &str,
    sort: Option<String>,
    filter: Option<Value>,
) -> String {
    // With no search and no filter every item matches, so one count says both (issue #525: on a table of millions of rows each
    // count reads the whole table); the list reads a missing `all` as `matching`.
    let counts = if search.trim().is_empty() && filter.is_none() {
        "matching"
    } else {
        "all,matching"
    };
    let mut q = format!(
        "fields={}&limit={size}&page={page}&count={counts}",
        enc(&fields.join(","))
    );
    q.push_str(&crate::api::search_param(search));
    if let Some(s) = sort {
        q.push_str(&format!("&sort={}", enc(&s)));
    }
    if let Some(f) = filter {
        q.push_str(&format!("&filter={}", enc(&f.to_string())));
    }
    q
}

#[cfg(test)]
mod tests {
    use super::{addresses, at, query};
    use serde_json::json;

    /// Issue #1378. New test: the address of a collection was written out in each call; `query` below is what comes after it.
    #[test]
    fn a_system_collection_is_read_through_its_own_route() {
        assert_eq!(at("articles"), "/items/articles");
        assert_eq!(at("files"), "/files");
        // A collection of the project with a reserved name is not read from Headla's own settings or jobs (issue #1470).
        assert_eq!(at("settings"), "/items/settings");
        assert_eq!(at("jobs"), "/items/jobs");
    }

    /// Issue #1861. New test: `query` below writes the address of a page, whose filter a person makes; here the keys come from an item, and
    /// it can link any number.
    #[test]
    fn many_keys_are_read_with_addresses_the_server_takes() {
        let longest: Vec<String> = (0..250).map(|i| format!("k{i:0>63}")).collect();
        let made = addresses("tags", &longest);
        assert_eq!(made.len(), 3);
        assert!(made.iter().all(|a| a.len() < 32 * 1024));
        assert!(made[0].starts_with("/items/tags?limit=100&sort=id&filter="));
        assert!(made[2].starts_with("/items/tags?limit=50&"));
        let named = |key: &String| made.iter().filter(|a| a.contains(key.as_str())).count();
        assert!(longest.iter().all(|key| named(key) == 1));
    }

    /// Issue #525. New test: `query` had none; the list's reading of the counts is in `pages/content/list_tests.rs`.
    #[test]
    fn a_list_with_no_search_or_filter_asks_for_one_count() {
        let fields = ["id".to_string(), "title".to_string()];
        let plain = query(&fields, 25, 2, " ", None, None);
        assert_eq!(plain, "fields=id%2Ctitle&limit=25&page=2&count=matching");
        let searched = query(&fields, 25, 1, "rust", Some("-views".into()), None);
        // A search carries the locale of the browser (`search_param`, issue #292), between the search and the sort.
        assert!(
            searched.contains("&count=all,matching&search=rust&locale=")
                && searched.ends_with("&sort=-views"),
            "{searched}"
        );
        let filtered = query(
            &fields,
            25,
            1,
            "",
            None,
            Some(json!({"status": {"_eq": "draft"}})),
        );
        assert!(
            filtered.contains("&count=all,matching&filter="),
            "{filtered}"
        );
    }
}
