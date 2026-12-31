//! The `related-item-title` format (admin half): the title of the related item. A cell shows the title only (an id means nothing to the
//! reader, issue #496); the id is in the tooltip when the format says so.

use crate::presentation::shared::{plain_cell, related_label, spoken};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `related-item-title` format.
#[derive(Default)]
struct Options {
    /// Write the id of the item after its title in the tooltip.
    show_id: bool,
}

headla_wire::json_read!(Options { show_id: default });

headla_core::registry_entry! {
    /// The view of the `related-item-title` format.
    RelatedItemTitle: "related-item-title"
}

/// The tooltip of a cell: the title, and `#<id>` after it when the format shows ids (not when the label already is `#<id>`, the
/// label of an item with no title).
fn tip(label: &str, id: Option<String>) -> String {
    match id {
        Some(id) if label != format!("#{id}") => format!("{label} #{id}"),
        _ => label.to_string(),
    }
}

impl FormatView for RelatedItemTitle {
    fn cell(&self, c: &Cell) -> Element {
        match c.v {
            Value::Object(_) => rsx! { span { "{related_label(c)}" } },
            _ => plain_cell(c),
        }
    }

    fn title(&self, c: &Cell) -> String {
        match c.v {
            Value::Object(_) => tip(
                &related_label(c),
                c.v.as_object()
                    .and_then(|item| item.get("id"))
                    .and_then(headla_core::Key::read_value)
                    .map(|k| k.to_string())
                    .filter(|_| read::<Options>(&c.f.format_options).show_id),
            ),
            _ => spoken(c),
        }
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("related-item-title", "m2o", serde_json::json!({"id": 1}))
    }
}

#[cfg(test)]
mod tests {
    use super::tip;

    /// The closest test is `a_timestamp_gives_its_full_date_and_time` (`shared/cells_tests.rs`): it needs no schema, and a related
    /// label needs a collection of the schema, so the text of the tooltip is a function of its own.
    #[test]
    fn the_tooltip_has_the_id_only_when_the_format_shows_it() {
        assert_eq!(tip("Mara Lindqvist", None), "Mara Lindqvist");
        let id = |s: &str| Some(s.to_string());
        assert_eq!(tip("Mara Lindqvist", id("1")), "Mara Lindqvist #1");
        assert_eq!(tip("#1", id("1")), "#1", "an item with no title is labelled with its id already");
        // A text key shows as it is written (issue #509).
        assert_eq!(tip("Hall A", id("hall-a")), "Hall A #hall-a");
    }

    use super::RelatedItemTitle;
    use crate::app::state::{CollectionInfo, FieldInfo, Schema};
    use crate::presentation::{Cell, FormatView};
    use dioxus::core::{Mutation, Mutations, VirtualDom};
    use dioxus::prelude::*;

    /// A related author with a title and an id, in a column whose format shows the id in the tooltip.
    fn author_column() -> (Schema, FieldInfo, serde_json::Value) {
        let name = FieldInfo { field: "name".into(), kind: "string".into(), ..FieldInfo::default() };
        let authors = CollectionInfo { name: "authors".into(), title_field: Some("name".into()), fields: vec![name], ..CollectionInfo::default() };
        let column = FieldInfo {
            field: "author".into(),
            kind: "m2o".into(),
            related: Some("authors".into()),
            format_options: serde_json::json!({"show_id": true}),
            ..FieldInfo::default()
        };
        let item = serde_json::json!({"id": 1, "name": "Mara Lindqvist"});
        (Schema { collections: vec![authors], ..Schema::default() }, column, item)
    }

    fn cell_app() -> Element {
        let (schema, f, v) = author_column();
        let env = crate::i18n::env();
        RelatedItemTitle.cell(&Cell { schema: &schema, f: &f, v: &v, env: &env })
    }

    // The closest test is the one above; it checks the tooltip text alone, and this one draws the cell (issue #1245, which the list-look
    // check of the browser cannot catch on the demo, where no column shows an id): only the title is drawn, the id is in the tooltip.
    #[test]
    fn the_cell_draws_only_the_title_when_the_id_is_shown_in_the_tooltip() {
        let mut dom = VirtualDom::new(cell_app);
        let mut drawn = Mutations::default();
        dom.rebuild(&mut drawn);
        let texts: Vec<String> = drawn
            .edits
            .iter()
            .filter_map(|m| match m {
                Mutation::CreateTextNode { value, .. } | Mutation::SetText { value, .. } => Some(value.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["Mara Lindqvist"], "the cell draws the title and nothing else");
        let (schema, f, v) = author_column();
        let env = crate::i18n::env();
        assert_eq!(RelatedItemTitle.title(&Cell { schema: &schema, f: &f, v: &v, env: &env }), "Mara Lindqvist #1");
    }
}
