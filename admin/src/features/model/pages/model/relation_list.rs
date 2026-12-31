//! The relations card: many-to-one links from or to this collection.

use crate::app::state::{AppState, Schema};
use crate::components::data_table::{sort_rows, use_table, Column, DataTable, Row};
use crate::features::model::api as model_api;
use crate::i18n::t;
use crate::presentation::relations as views;
use crate::presentation::RelationInfo;
use dioxus::prelude::*;
use headla_core::model::relations;
use headla_core::SortKey;
use headla_wire::model::Relation;

fn columns() -> Vec<Column> {
    vec![
        Column::new("field", &t!("common-field"))
            .sortable()
            // Two growing columns and the rule fit the card beside the page's other card without a sideways scroll (issue #1061).
            .min(130)
            .grow(),
        Column::new("points_to", &t!("model-model-points-to"))
            .sortable()
            .min(130)
            .grow(),
        Column::new("on_delete", &t!("model-model-when-target-is-deleted")).min(240),
    ]
}

/// A relation with the two sortable columns spelled out: (field as `collection.field`, what it points to as `collection.id`).
fn keyed(r: &Relation) -> (String, String) {
    (
        format!("{}.{}", r.collection, r.field),
        format!("{}.id", r.related_collection.clone().unwrap_or_default()),
    )
}

/// What happens to a link when its target is deleted: the delete rule of the many-to-one kind, the only kind
/// the list holds (the registry in `headla_core`).
fn on_delete() -> &'static str {
    relations::kind("m2o").map_or("", |k| k.delete_rule().label())
}

fn row(i: usize, k: &(String, String)) -> Row {
    let (field, points) = k.clone();
    let rule = on_delete();
    let (cell_field, cell_points) = (field.clone(), points.clone());
    Row {
        id: i.to_string(),
        cells: vec![
            rsx! { span { class: "mono", "{cell_field}" } },
            rsx! { span { class: "mono", "{cell_points}" } },
            rsx! { span { class: "dimmed", "{rule}" } },
        ],
        text: vec![field.clone(), points.clone(), rule.into()],
        title: field.clone(),
        shown: vec![],
        details: vec![
            (t!("common-field"), field),
            (t!("model-model-points-to"), points),
            (t!("model-model-when-target-is-deleted"), rule.into()),
        ],
        open: None,
        changes: vec![],
    }
}

/// The diagram a relation's kind draws: the kind of the field that holds it (many-to-one when the schema does not say).
fn diagram_of(schema: &Schema, r: &Relation) -> Element {
    let (owner, field) = (r.collection.clone(), r.field.clone());
    let kind = schema
        .collection(&owner)
        .and_then(|c| c.fields.iter().find(|f| f.field == field))
        .map_or("m2o".to_string(), |f| f.kind.clone());
    let info = RelationInfo {
        owner,
        field,
        target: r.related_collection.clone().unwrap_or_default(),
        junction: String::new(),
        junction_default: String::new(),
        alias: String::new(),
        required: false,
        on_delete: String::new(),
    };
    views::view(&kind).diagram(&info)
}

#[component]
pub fn RelationsCard(collection: String) -> Element {
    let st = use_context::<AppState>();
    let columns = columns();
    let table = use_table("model.relations", &columns, 25);
    let relations = use_resource(move || async move {
        let _ = (st.version)();
        model_api::relations(st).await
    });
    let found: Vec<Relation> = relations
        .read()
        .clone()
        .and_then(|r| r.ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|r| {
            r.collection == collection || r.related_collection.as_deref() == Some(&collection)
        })
        .collect();
    let mut rels: Vec<(String, String)> = found.iter().map(keyed).collect();
    sort_rows(
        &mut rels,
        table.sort_param(),
        &["field", "points_to"],
        |k, column| SortKey::text(if column == "field" { &k.0 } else { &k.1 }),
    );
    let rows: Vec<Row> = rels.iter().enumerate().map(|(i, k)| row(i, k)).collect();
    let schema = st.schema.read().clone().unwrap_or_default();
    let drawn: Vec<Element> = found.iter().map(|r| diagram_of(&schema, r)).collect();
    rsx! {
        DataTable {
            table,
            columns,
            rows,
            noun: t!("model-model-noun-relation"),
            nouns: t!("model-model-nouns-relations"),
            empty: t!("model-model-no-relations-involve-this-collection"),
            testid: "relations-table",
            row_testid: "relation-row",
            toolbar: rsx! { h3 { class: "card-title", style: "margin:0", {t!("common-relations")} } },
        }
        if !drawn.is_empty() {
            div { class: "card rel-diagrams", "data-testid": "relation-diagrams",
                h3 { class: "card-title", style: "margin:0", {t!("model-model-diagrams")} }
                for (i, d) in drawn.into_iter().enumerate() {
                    div { key: "{i}", {d} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_wire::model::RelationSchema;

    fn link(collection: &str, field: &str, to: Option<&str>) -> Relation {
        Relation {
            collection: collection.into(),
            field: field.into(),
            related_collection: to.map(String::from),
            schema: RelationSchema::default(),
        }
    }

    #[test]
    fn a_relation_is_keyed_by_where_it_starts_and_what_it_points_to() {
        let (field, points) = keyed(&link("posts", "author", Some("people")));
        assert_eq!(
            (field.as_str(), points.as_str()),
            ("posts.author", "people.id")
        );
        assert_eq!(keyed(&link("posts", "x", None)).1, ".id");
    }

    #[test]
    fn the_rows_say_the_delete_rule_of_the_kind() {
        let r = row(0, &("posts.author".into(), "people.id".into()));
        assert_eq!(r.id, "0");
        assert_eq!(r.text[2], on_delete());
    }
}
