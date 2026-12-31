//! `/activity`: the log of changes.

use crate::api::enc;
use crate::api::parts::in_parts;
use crate::api::typed::read;
use crate::app::state::AppState;
use headla_wire::activity::Entry;

/// Which entries to ask for; an empty value means "any".
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Filter {
    pub user: String,
    pub action: String,
    pub collection: String,
    /// One item of that collection (needs `collection`).
    pub item: String,
    /// First day (`YYYY-MM-DD`).
    pub from: String,
    /// Last day (`YYYY-MM-DD`).
    pub to: String,
}

impl Filter {
    /// This filter with every value `fixed` sets taking the place of this one's.
    pub fn merged(&self, fixed: &Filter) -> Filter {
        let pick = |own: &String, pinned: &String| {
            if pinned.is_empty() {
                own.clone()
            } else {
                pinned.clone()
            }
        };
        Filter {
            user: pick(&self.user, &fixed.user),
            action: pick(&self.action, &fixed.action),
            collection: pick(&self.collection, &fixed.collection),
            item: pick(&self.item, &fixed.item),
            from: pick(&self.from, &fixed.from),
            to: pick(&self.to, &fixed.to),
        }
    }

    /// The query parameters this filter sets.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        [
            ("user", &self.user),
            ("action", &self.action),
            ("collection", &self.collection),
            ("item", &self.item),
            ("from", &self.from),
            ("to", &self.to),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k, v.clone()))
        .collect()
    }
}

/// The zone the days of `filter` are days of, as a query parameter: the zone every time of the list is shown in, so a day picked
/// is the day the rows show (review 2 of issue #109). None when no day is picked.
fn zone_param(filter: &Filter, zone: &str) -> Option<String> {
    let picked = !filter.from.is_empty() || !filter.to.is_empty();
    picked.then(|| format!("zone={}", enc(zone)))
}

/// `limit` entries from `offset`, newest first unless `sort` says otherwise
/// (`-user`, `action`, …), narrowed by `filter`. Entries that are too much for one answer are read in parts.
pub async fn page(
    st: AppState,
    limit: usize,
    offset: usize,
    sort: Option<String>,
    filter: &Filter,
) -> Result<Vec<Entry>, String> {
    let sort = sort.map(|s| ("sort", s));
    let set = sort.into_iter().chain(filter.pairs());
    let mut query: Vec<String> = set.map(|(k, v)| format!("{k}={}", enc(&v))).collect();
    query.extend(zone_param(filter, &crate::i18n::zone::zone_name()));
    let path = match query.is_empty() {
        true => "/activity".to_string(),
        false => format!("/activity?{}", query.join("&")),
    };
    in_parts(st, &path, limit, offset, |entry: &Entry| entry.id).await
}

/// The latest change of one item with this action (`create` or `update`), if the log has one; `item` is the item's id as text.
pub async fn latest_change(
    st: AppState,
    collection: &str,
    item: &str,
    action: &str,
) -> Result<Option<Entry>, String> {
    let path = format!(
        "/activity?limit=1&collection={}&item={}&action={}",
        enc(collection),
        enc(item),
        enc(action)
    );
    let list: Vec<Entry> = read(st, &path).await?;
    Ok(list.into_iter().next())
}

/// The newest entry of one role in the log: a change of the role, of its grants or of its row policies (`role`, issue #423).
pub async fn latest_of_role(st: AppState, role: &str) -> Result<Option<Entry>, String> {
    let list: Vec<Entry> = read(st, &format!("/activity?limit=1&role={}", enc(role))).await?;
    Ok(list.into_iter().next())
}

/// The latest changes of one item, newest first.
pub async fn history(
    st: AppState,
    collection: &str,
    id: headla_core::Key,
    limit: usize,
) -> Result<Vec<Entry>, String> {
    let path = format!("/activity?collection={}&item={id}", enc(collection));
    in_parts(st, &path, limit, 0, |entry: &Entry| entry.id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_value_wins_over_the_chosen_one() {
        let chosen = Filter {
            user: "u2".into(),
            action: "update".into(),
            ..Default::default()
        };
        let pinned = Filter {
            user: "u1".into(),
            ..Default::default()
        };
        let m = chosen.merged(&pinned);
        assert_eq!((m.user.as_str(), m.action.as_str()), ("u1", "update"));
    }

    #[test]
    fn only_the_set_filters_become_parameters() {
        assert!(Filter::default().pairs().is_empty());
        let f = Filter {
            user: "u1".into(),
            action: "update".into(),
            from: "2026-11-01".into(),
            ..Default::default()
        };
        assert_eq!(
            f.pairs(),
            vec![
                ("user", "u1".to_string()),
                ("action", "update".to_string()),
                ("from", "2026-11-01".to_string())
            ]
        );
        // Review 2 of issue #109: picked days are days of the zone the list shows its times in; no day, no zone.
        let zone = zone_param(&f, "Asia/Yangon");
        assert_eq!(zone.as_deref(), Some("zone=Asia%2FYangon"));
        assert_eq!(zone_param(&Filter::default(), "Asia/Yangon"), None);
    }
}
