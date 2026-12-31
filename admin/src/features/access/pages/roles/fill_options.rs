//! The items a link row of the "Fill in" block offers (issue #1444): the same list the item form gives the field's own control, as
//! (key, label), so a person picks the item and never types its raw key. The item a stored preset names is always a choice: it is looked
//! up by its key when it is past the first items, and offered by its key when it can not be read, so the row never reads "no author" for
//! a value that is set.

use super::preset::FillField;
use crate::app::state::{AppState, FieldInfo, Schema};
use crate::features::items::api as items_api;
use crate::i18n::t;
use crate::util::option_label::option_label;

/// How many times the first items of a link the block lists at most (a button asks for more, up to this).
pub const MOST_REACH: u64 = 25;

/// The choices of a link: "none", the `first` items, the `found` ones beyond them, and the stored `key` by itself when it is in neither
/// (the item is gone, may not be read, or a request failed). A name that two items share says the key too.
pub fn offered(
    first: Vec<(String, String)>,
    found: Vec<(String, String)>,
    key: &str,
) -> Vec<(String, String)> {
    let mut items = first;
    for item in found {
        if !items.iter().any(|(id, _)| *id == item.0) {
            items.push(item);
        }
    }
    let items = with_key(items, key);
    let names: Vec<String> = items.iter().map(|(_, l)| l.clone()).collect();
    let mut out = vec![(String::new(), t!("common-none-option"))];
    out.extend(
        items
            .into_iter()
            .map(|(id, l)| (id.clone(), option_label(&l, &id, &names))),
    );
    out
}

/// The choices with the `key` the row holds now, by itself when a read that began before it was chosen does not list it.
pub fn with_key(mut list: Vec<(String, String)>, key: &str) -> Vec<(String, String)> {
    if !key.is_empty() && !list.iter().any(|(id, _)| id == key) {
        list.push((key.to_string(), key.to_string()));
    }
    list
}

/// The field with its own control, as a value that may be left out. A link takes the plain `relation` control (an item of the list the block
/// loads, never "Create new": a preset holds a key), and that control lists at least the `listed` choices the block holds.
pub fn control_for(f: &FillField, listed: usize) -> FieldInfo {
    let mut info = f.info.clone();
    info.readonly = false;
    info.required = false;
    info.help_text.clear();
    if info.points_at_one() {
        info.control = "relation".into();
        let limit = info.relation_limit().max(listed as u64);
        let mut options = info
            .control_options
            .as_object()
            .cloned()
            .unwrap_or_default();
        options.insert("limit".into(), limit.into());
        info.control_options = options.into();
    }
    info
}

/// What a link row has to choose from: the `list` (with "none"), how many items the first request returned (`fetched`, not counting the
/// stored key nor the item looked up by it), the times of the limit that read (`reached`; less than asked when a larger read failed and the
/// items of the last one that worked are kept), and whether a request failed (the row then says so).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Choices {
    pub list: Vec<(String, String)>,
    pub fetched: usize,
    pub reached: u64,
    pub failed: bool,
}

/// The choices from the answers of the two requests: a failed one is kept as `failed` and offers nothing, and the stored `key` is still a choice.
pub fn settle(
    first: Result<Vec<(String, String)>, String>,
    found: Result<Vec<(String, String)>, String>,
    key: &str,
    reached: u64,
) -> Choices {
    let failed = first.is_err() || found.is_err();
    let first = first.unwrap_or_default();
    Choices {
        fetched: first.len(),
        reached,
        list: offered(first, found.unwrap_or_default(), key),
        failed,
    }
}

/// The choices of one link field. `reach` times the field's limit of items is read; the stored item is looked up by its key when it lies
/// beyond them.
pub async fn load_one(
    st: AppState,
    f: FillField,
    schema: Schema,
    key: String,
    reach: u64,
) -> Choices {
    let rel = f.info.related.clone().unwrap_or_default();
    let rc = schema.collection(&rel).cloned().unwrap_or_default();
    let named = |items: Vec<headla_wire::items::Item>| -> Vec<(String, String)> {
        items
            .iter()
            .filter_map(|it| it.id().map(|id| (id, rc.label_of(it))))
            .collect()
    };
    // A larger read that fails (a short fault, or a limit the server refuses) falls back to the last smaller one, so the items that were
    // listed stay and the row says the read failed.
    let (mut at, mut failed) = (reach.max(1), false);
    let first = loop {
        let one = items_api::options(st, &rel, f.info.relation_limit().saturating_mul(at)).await;
        if one.is_ok() || at <= 1 {
            break one.map(&named);
        }
        (at, failed) = ((at / 5).max(1), true);
    };
    let missing = !key.is_empty()
        && first
            .as_ref()
            .map_or(true, |l| !l.iter().any(|(id, _)| *id == key));
    let found = match (missing, f.info.link_key(&key)) {
        (true, Some(k)) => {
            let keys = [k.to_string()];
            items_api::by_keys(st, &rel, &keys).await.map(&named)
        }
        _ => Ok(vec![]),
    };
    let mut got = settle(first, found, &key, at);
    got.failed |= failed;
    got
}

/// Is a list full, so that more items may lie beyond it? `listed` is how many items the first request returned.
pub fn may_have_more(listed: usize, limit: u64, reach: u64) -> bool {
    reach < MOST_REACH && listed as u64 >= limit.saturating_mul(reach)
}

#[cfg(test)]
#[path = "fill_options_tests.rs"]
mod tests;
