//! The choices of the relation fields of the item form: the items of the other collection, as (id, label). A field that starts with the signed-in
//! person (`default_to_me`, issue #317) lists that person's own item first, and says which it is, so a new item can start with it.

use crate::app::state::{AppState, CollectionInfo, FieldInfo, Schema, RELATIONS};
use crate::features::items::api as items_api;
use crate::i18n::t;
use crate::presentation::shared::Offered;
use crate::util::option_label::option_label;
use dioxus::prelude::ReadableExt;
use headla_wire::items::Item;
use std::collections::HashMap;

/// What the relation fields offer, and who the signed-in person is in them.
#[derive(Clone, Default, PartialEq)]
pub struct Choices {
    /// What each relation field offers, by the key of the field.
    pub options: HashMap<String, Offered>,
    /// For a field that starts with the signed-in person: the id of their own item.
    pub mine: HashMap<String, String>,
}

/// The item whose `user_id` is the signed-in person first, the others after it in their order.
pub fn own_first<'a>(items: &'a [Item], me: &str) -> Vec<&'a Item> {
    let mine = |it: &&Item| it.field("user_id").as_str() == Some(me);
    let (own, others): (Vec<&Item>, Vec<&Item>) = items.iter().partition(mine);
    own.into_iter().chain(others).collect()
}

/// (id, label) choices for every relation field (the items of the other collection). All fields ask at the same time, so the wait is that of
/// the slowest answer and not the sum of them (issue #1394).
pub async fn relation_options(st: AppState, info: CollectionInfo, schema: Schema) -> Choices {
    let me = st
        .me
        .peek()
        .as_ref()
        .map(|m| m.user.id.clone())
        .unwrap_or_default();
    let asks = info
        .fields
        .iter()
        .filter(|f| RELATIONS.contains(&f.kind.as_str()))
        .map(|f| one_field(st, f, &schema, &me));
    let mut out = Choices::default();
    for (field, opts, own) in futures_util::future::join_all(asks).await {
        out.options.insert(field.clone(), opts);
        if let Some(id) = own {
            out.mine.insert(field, id);
        }
    }
    out
}

/// The key of one relation field, and what [`offered`] makes of the answer to its question.
async fn one_field(
    st: AppState,
    f: &FieldInfo,
    schema: &Schema,
    me: &str,
) -> (String, Offered, Option<String>) {
    let rel = f.related.clone().unwrap_or_default();
    let rc = schema.collection(&rel).cloned().unwrap_or_default();
    let answer = items_api::options(st, &rel, f.relation_limit()).await;
    let (choices, own) = offered(f, &rc, answer, me);
    (f.field.clone(), choices, own)
}

/// What the field `f` offers when the items of its collection `rc` were asked for, and for a field that starts with the signed-in person
/// (`me`) the id of their own item. An answer that failed is kept: it does not mean that there is nothing to pick (issue #1698).
fn offered(
    f: &FieldInfo,
    rc: &CollectionInfo,
    answer: Result<Vec<Item>, String>,
    me: &str,
) -> (Offered, Option<String>) {
    let fetched = match answer {
        Ok(items) => items,
        Err(why) => return (Offered::Failed(why), None),
    };
    let mut opts = match f.holds_many() {
        true => vec![],
        false => vec![(String::new(), t!("common-none-option"))],
    };
    let listed: Vec<&Item> = if f.defaults_to_me() {
        own_first(&fetched, me)
    } else {
        fetched.iter().collect()
    };
    let own = (f.defaults_to_me() && !me.is_empty())
        .then(|| listed.first())
        .flatten()
        .filter(|it| it.field("user_id").as_str() == Some(me))
        .and_then(|it| it.id());
    let labels: Vec<String> = listed.iter().map(|it| rc.label_of(it)).collect();
    for (it, label) in listed.iter().zip(&labels) {
        let id = it.id().unwrap_or_default();
        opts.push((id.clone(), option_label(label, &id, &labels)));
    }
    (Offered::Known(opts), own)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    // The closest test is `values::tests::a_name_in_a_relation_list_has_a_number_only_when_another_item_has_the_same_name`; it cannot be extended
    // because it is about the words of one option, and this is about the order of the list (issue #317).
    #[test]
    fn the_signed_in_persons_own_item_is_offered_first() {
        let item = |id: i64, user: Value| Item::of([("id", json!(id)), ("user_id", user)]);
        let items = vec![
            item(1, json!("u-1")),
            item(2, json!("u-2")),
            item(3, Value::Null),
        ];
        let ids: Vec<Option<String>> = own_first(&items, "u-2").iter().map(|it| it.id()).collect();
        assert_eq!(ids, ["2", "1", "3"].map(|k| Some(k.to_string())));
        let none: Vec<Option<String>> = own_first(&items, "u-9").iter().map(|it| it.id()).collect();
        assert_eq!(
            none,
            ["1", "2", "3"].map(|k| Some(k.to_string())),
            "nobody's own: the order stays"
        );
    }

    // The closest test is the one above; it cannot be extended because it is about the order of items that came, and this is about the
    // answer itself (issue #1698).
    #[test]
    fn an_answer_that_failed_is_not_an_empty_list() {
        for kind in RELATIONS {
            let f = FieldInfo::of_kinds("link", kind, &[]);
            let to = |answer| offered(&f, &CollectionInfo::default(), answer, "u-1").0;
            let failed = to(Err("no answer".into()));
            assert_eq!(failed, Offered::Failed("no answer".into()), "{kind}");
            let none = to(Ok(vec![]));
            assert!(matches!(none, Offered::Known(_)), "{kind}: {none:?}");
        }
    }
}
