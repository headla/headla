//! What the views of a field that holds many items (one-to-many, many-to-many) share: the items a picker lists, as
//! options, and the titles of the items a cell shows.

use super::Offered;
use crate::app::state::FieldInfo;
use crate::components::Opt;
use crate::i18n::{isolate_each, t};
use crate::presentation::Cell;

/// The items to pick from as options: the ones the page loaded (never the empty "none" choice), at most `limit`.
pub fn picks(options: &Offered, limit: usize) -> Vec<Opt> {
    let mut out: Vec<Opt> = options
        .pairs()
        .iter()
        .filter(|(v, _)| !v.is_empty())
        .map(|(v, l)| Opt::new(v, l))
        .collect();
    out.truncate(limit.max(1));
    out
}

/// The items a picker of `f` lists: [`picks`] up to the `limit` of its options (200 when not set).
pub fn listed(f: &FieldInfo, options: &Offered) -> Vec<Opt> {
    picks(options, f.relation_limit() as usize)
}

/// What a tag picker lists: [`listed`], and without the choices (they load, or could not be read) one option with a short "…" label for each
/// saved key (a key can be a long id that would wrap), so the chips are drawn at once at the height of a line (issue #1394).
pub fn listed_or_saved(f: &FieldInfo, options: &Offered, value: &[String]) -> Vec<Opt> {
    match options {
        Offered::Known(_) => listed(f, options),
        Offered::Loading | Offered::Failed(_) => value.iter().map(|v| Opt::new(v, "…")).collect(),
    }
}

/// The title of each related item of a value (a list of items), in order.
pub fn titles(c: &Cell) -> Vec<String> {
    let rel = c.f.related.clone().unwrap_or_default();
    let Some(col) = c.schema.collection(&rel) else {
        return vec![];
    };
    c.v.as_array()
        .into_iter()
        .flatten()
        .filter(|item| item.is_object())
        .map(|item| col.label_of_related(item))
        .collect()
}

/// "news, rust and 2 more": the first `shown` titles and how many are left.
pub fn summary(titles: &[String], shown: usize) -> String {
    let more = titles.len().saturating_sub(shown);
    let named: Vec<&String> = titles.iter().take(shown).collect();
    let head = isolate_each(&named);
    match more {
        0 => head,
        n => t!("shared-many-and-more", head = head, n = n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(v: &str, l: &str) -> (String, String) {
        (v.to_string(), l.to_string())
    }

    #[test]
    fn the_none_choice_is_left_out_and_the_list_is_cut_at_the_limit() {
        let all = Offered::Known(vec![
            pair("", &t!("common-none-option")),
            pair("1", "a"),
            pair("2", "b"),
            pair("3", "c"),
        ]);
        let values: Vec<String> = picks(&all, 2).into_iter().map(|o| o.value).collect();
        assert_eq!(values, ["1", "2"]);
        assert!(picks(&Offered::Loading, 5).is_empty());
        assert_eq!(
            picks(&all, 0).len(),
            1,
            "a limit of nothing still lists one"
        );
        // A picker lists as many as the `limit` of its field's options (issue #532), 200 when not set.
        let mut f = FieldInfo {
            control_options: serde_json::json!({"limit": 2}),
            ..Default::default()
        };
        assert_eq!(listed(&f, &all).len(), 2);
        f.control_options = serde_json::json!({});
        assert_eq!(listed(&f, &all).len(), 3);
    }

    #[test]
    fn saved_tags_are_listed_while_the_choices_are_on_their_way() {
        let f = FieldInfo::default();
        let saved = ["1".to_string(), "3".to_string()];
        for without in [Offered::Loading, Offered::Failed("no answer".into())] {
            let drawn: Vec<String> = listed_or_saved(&f, &without, &saved)
                .into_iter()
                .map(|o| o.value)
                .collect();
            assert_eq!(drawn, ["1", "3"], "{without:?}");
        }
        assert!(
            listed_or_saved(&f, &Offered::Known(vec![]), &saved).is_empty(),
            "known choices win"
        );
    }

    #[test]
    fn a_summary_names_the_first_titles_and_counts_the_rest() {
        let t: Vec<String> = ["news", "rust", "web", "misc"].map(String::from).to_vec();
        assert_eq!(summary(&t, 2), "news, rust and 2 more");
        assert_eq!(summary(&t, 9), "news, rust, web, misc");
        assert_eq!(summary(&[], 3), "");
    }
}
