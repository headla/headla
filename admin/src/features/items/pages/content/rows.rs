//! The items table's columns and rows: one column per visible field, the
//! first few shown and the rest available from the column menu.

use super::cells::{cell, cell_title};
use crate::app::state::{CollectionInfo, FieldInfo, Schema, RELATIONS};
use crate::components::data_table::{Column, Row};
use crate::components::{badge_width, date_width};
use crate::features::items;
use crate::i18n::dates::Style;
use crate::presentation::controls;
use crate::presentation::formats as format;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::items::Item;

/// How many short fields show before the user picks more.
const SHOWN: usize = 6;

/// Fields a table can show: everything except hidden fields and the ones the person may not read (issue #586: no empty column).
fn listed(info: &CollectionInfo) -> Vec<&FieldInfo> {
    info.readable_fields().filter(|f| !f.hidden).collect()
}

/// The fields one page of the table asks for: every column, and the item behind each relation field the person may read (a write-only
/// one would have its read refused, issue #730).
pub fn fields(info: &CollectionInfo) -> Vec<String> {
    let relations = info
        .readable_fields()
        .filter(|f| RELATIONS.contains(&f.kind.as_str()));
    let mut fields = vec!["*".to_string()];
    fields.extend(relations.map(|f| format!("{}.*", f.field)));
    fields
}

/// Are the values of the field colours (its control's sample is a colour code)?
fn holds_colours(f: &FieldInfo) -> bool {
    controls::view(&f.control)
        .sample(f)
        .is_some_and(|v| crate::presentation::shared::colour_of_field(f, &v).is_some())
}

/// A column's width and whether it takes the free space, by the kind of
/// field: ids, flags, numbers, badges and dates are narrow and fixed;
/// titles, names and text share what is left.
pub fn sizing(f: &FieldInfo) -> (u32, bool) {
    match f.kind.as_str() {
        // "ID", its sort arrow and its menu button, whole, and an ID of three digits beside the 52 px end padding that holds the menu
        // button (reviews of issue #109: 72 px cut the heading to "I.", 80 px cut "438" to "4..").
        _ if f.primary => (92, false),
        "boolean" => (104, false),
        "integer" | "float" => (84, false),
        "dateTime" => (date_width(Style::DateTime), false),
        "uuid" => (300, false),
        "m2o" => (130, false),
        "o2m" | "m2m" => (220, true),
        _ if !f.choices.is_empty() => (120, false),
        // A field of colours shows a swatch (and its code at most): narrow, like a flag (issue #249).
        _ if holds_colours(f) => (120, false),
        "json" => (200, true),
        "text" => (260, true),
        "string" if matches!(f.field.as_str(), "title" | "name") => (200, true),
        "string" => (120, true),
        _ => (120, false),
    }
}

/// The first field with choices: the status of an item.
fn status_field(info: &CollectionInfo) -> Option<String> {
    listed(info)
        .into_iter()
        .find(|f| !f.choices.is_empty())
        .map(|f| f.field.clone())
}

/// One column per listed field. Long text starts hidden, as does anything
/// past the first [`SHOWN`] columns.
pub fn columns(info: &CollectionInfo) -> Vec<Column> {
    let mut shown = 0;
    listed(info)
        .into_iter()
        .map(|f| {
            let (width, grow) = sizing(f);
            // A column of badges is as wide as its longest label.
            let width = if f.choices.is_empty() {
                width
            } else {
                let codes: Vec<&str> = f.choices.iter().map(String::as_str).collect();
                badge_width(&codes).max(width)
            };
            // A field that holds many items has no value of its own to sort by.
            let mut col = Column::new(&f.field, &f.title()).min(width);
            if matches!(f.kind.as_str(), "integer" | "float") && !f.primary {
                // Room for the header, its arrow and the gap before the divider.
                col = col.numeric().min(width.max(112));
            } else if f.primary && matches!(f.kind.as_str(), "integer" | "float") {
                // One style for every ID column: a number on the right, as wide as "ID" and its arrow (issue #341).
                // The header holds "ID", its arrow and its menu button: 72 px cut it to "I." (issue #269 review).
                col = col.numeric().min(width.max(96));
            }
            // Every short text shares the free room (a slug and an email are not cut while the title has room to spare, issue #341); the field
            // that names an item starts widest.
            if !f.no_column() {
                col = col.sortable().filterable();
            }
            if grow {
                col = col.grow();
            }
            if f.kind != "text" && shown < SHOWN {
                shown += 1;
                col
            } else {
                col.hidden()
            }
        })
        .collect()
}

/// The columns on a phone: the title of the item first and then its status (the first field with choices), and every other column starts hidden (the
/// column menu brings them back), so the first screen of the table is what tells the items apart and not a column of ids.
/// `extra` more columns stay (the first narrow ones after the title and the status: not the key, not a long text), for a window with room for them;
/// a collection with no status keeps one narrow column in its place.
pub fn for_phone(info: &CollectionInfo, cols: Vec<Column>, extra: usize) -> Vec<Column> {
    let title = info.label_field();
    let status = status_field(info);
    // With no status, its place goes to the next narrow column (a colour swatch beside the name, issue #249).
    let extra = extra + usize::from(status.is_none());
    let wanted: Vec<String> = [title, status].into_iter().flatten().collect();
    let (mut first, rest): (Vec<Column>, Vec<Column>) =
        cols.into_iter().partition(|c| wanted.contains(&c.key));
    first.sort_by_key(|c| wanted.iter().position(|w| *w == c.key));
    let shown = |c: &&Column| c.key != "id" && c.visible;
    let mut keys: Vec<String> = rest
        .iter()
        .filter(|c| !c.grow && shown(c))
        .take(extra)
        .map(|c| c.key.clone())
        .collect();
    // With no narrow column for a place, the next text column takes it: a row is not the name alone (issue #545 review).
    if first.len() + keys.len() < 2 {
        keys.extend(
            rest.iter()
                .filter(|c| c.grow && shown(c))
                .take(1)
                .map(|c| c.key.clone()),
        );
    }
    let (more, rest): (Vec<Column>, Vec<Column>) =
        rest.into_iter().partition(|c| keys.contains(&c.key));
    first.extend(more);
    first
        .into_iter()
        .map(|mut c| {
            c.visible = true;
            // Two columns and the checkbox fit a phone without a sideways scroll, the title taking what the narrow ones leave; a badge keeps the
            // room of its longest word, so "Published" is not cut (issue #341).
            c.min = c.min.min(if c.grow { 120 } else { 150 });
            c
        })
        .chain(rest.into_iter().map(Column::hidden))
        .collect()
}

/// How a value looks in the right panel: what its control says (Markdown is written out), else the cell of the table.
fn look(f: &FieldInfo, text: &str, cell: &Element) -> Element {
    controls::view(&f.control)
        .summary(text)
        .unwrap_or_else(|| cell.clone())
}

fn row(
    info: &CollectionInfo,
    schema: &Schema,
    fields: &[&FieldInfo],
    (item, terms): (&Item, &[String]),
) -> Row {
    let id = super::super::key_of(item);
    let value = |f: &FieldInfo| item.field(&f.field).clone();
    let text: Vec<String> = fields
        .iter()
        .map(|f| cell_title(schema, f, &value(f)))
        .collect();
    // A cell marks the search terms it matches; without a search it is the plain cell.
    let cells: Vec<Element> = fields
        .iter()
        .map(|f| {
            format::marked(schema, f, &value(f), terms)
                .unwrap_or_else(|| cell(schema, f, &value(f)))
        })
        .collect();
    // The right panel shows the values that have one, each in the format of its field (Markdown written out, not as its source).
    let kept: Vec<usize> = (0..fields.len()).filter(|i| !text[*i].is_empty()).collect();
    let shown = kept
        .iter()
        .map(|i| look(fields[*i], &text[*i], &cells[*i]))
        .collect();
    Row {
        id: id.map(|k| k.to_string()).unwrap_or_default(),
        cells,
        title: info.label_of(item),
        details: kept
            .iter()
            .map(|i| (fields[*i].title(), text[*i].clone()))
            .collect(),
        shown,
        text,
        open: id.map(|id| Route::Items(items::Route::Edit(info.name.clone(), id))),
        changes: vec![],
    }
}

/// The rows, with their cells in the order of `columns` (the order of the fields is not the order of the columns on a phone, where the title
/// comes first). `terms` are the terms of the search box, which the cells mark where they match.
pub fn rows(
    info: &CollectionInfo,
    schema: &Schema,
    items: &[Item],
    columns: &[Column],
    terms: &[String],
) -> Vec<Row> {
    let all = listed(info);
    let fields: Vec<&FieldInfo> = columns
        .iter()
        .filter_map(|c| all.iter().copied().find(|f| f.field == c.key))
        .collect();
    items
        .iter()
        .map(|i| row(info, schema, &fields, (i, terms)))
        .collect()
}

/// The item page for a row id.
pub fn route_of(collection: &str, id: &str) -> Option<Route> {
    id.parse()
        .ok()
        .map(|i| Route::Items(items::Route::Edit(collection.to_string(), i)))
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
