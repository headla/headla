//! The two traits of the admin registries: the view of a control (the editor in the item form) and the
//! view of a format (a table cell). The descriptions, the options and the checks of the same ids are
//! in `headla_core::presentation`.

use super::shared::{spoken, Ctl, Offered};
use crate::app::state::{FieldInfo, Schema};
use dioxus::prelude::*;
use headla_core::presentation::FormatEnv;
use headla_core::Entry;
use serde_json::Value;

/// One entry of the components gallery: a field that shows what the control or the format looks like,
/// and a value for it. Every control and every format has one (the trait asks for it), and the gallery
/// page draws one card per entry of the registries.
#[derive(Clone, Debug, PartialEq)]
pub struct Gallery {
    pub field: FieldInfo,
    pub value: Value,
    /// For a relation: the items to pick from.
    pub items: Offered,
}

impl Gallery {
    /// A field of `kind` edited with the control `id`, holding `value`.
    pub fn control(id: &str, kind: &str, value: Value) -> Gallery {
        let field = FieldInfo {
            field: format!("sample-{id}"),
            kind: kind.to_string(),
            control: id.to_string(),
            control_options: Value::Object(Default::default()),
            format: "plain".to_string(),
            format_options: Value::Object(Default::default()),
            ..FieldInfo::default()
        };
        Gallery {
            field,
            value,
            items: Offered::default(),
        }
    }

    /// A field of `kind` shown with the format `id`, holding `value`.
    pub fn format(id: &str, kind: &str, value: Value) -> Gallery {
        let mut gallery = Gallery::control("text", kind, value);
        gallery.field.field = format!("sample-{id}");
        gallery.field.format = id.to_string();
        gallery
    }

    /// The options of the control (or, for a format, of the format).
    pub fn options(mut self, options: Value) -> Gallery {
        if self.field.format == "plain" {
            self.field.control_options = options;
        } else {
            self.field.format_options = options;
        }
        self
    }

    /// The choices of the field.
    pub fn choices(mut self, choices: &[&str]) -> Gallery {
        self.field.choices = choices.iter().map(|c| c.to_string()).collect();
        self
    }

    /// The items a relation picks from.
    pub fn items(mut self, items: &[(&str, &str)]) -> Gallery {
        self.items = Offered::Known(
            items
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
        );
        self
    }
}

/// A control: the editor of a field in the item form and in the live preview of the data model editor.
pub trait ControlView: Entry {
    /// The editor with its label and help text (`Ctl` carries the field, the value and what to call).
    fn editor(&self, c: &Ctl) -> Element;

    /// Does the control need the whole width of the form?
    fn wide(&self) -> bool {
        false
    }

    /// Plain help under a technical control (a slug, Markdown), shown when the field has no help text of its own (issue #316); None: nothing.
    fn help(&self) -> Option<String> {
        None
    }

    /// The entry of the components gallery.
    fn gallery(&self) -> Gallery;

    /// How a value of this control looks in the right panel of a list, when that is not the cell of the table (Markdown is written out); None:
    /// as the cell.
    fn summary(&self, _text: &str) -> Option<Element> {
        None
    }

    /// The value with nothing left out, for a person who is about to make it live (issue #1936); None: as its format writes it whole.
    fn exact(&self, text: &str) -> Option<Element> {
        self.summary(text)
    }

    /// Does the help text only say how to write the value (the marks of Markdown)? A field that is only read then leaves it out.
    fn help_is_for_writing(&self) -> bool {
        false
    }

    /// What is wrong with the text the form holds for the field (text that was typed and is not a value), worded for the
    /// person; None when it is fine. A form that finds a problem does not save, and says it.
    fn problem(&self, _f: &FieldInfo, _text: &str) -> Option<String> {
        None
    }

    /// A value of this control to show in the preview of the data model editor; None: the sample of
    /// the data type.
    fn sample(&self, _f: &FieldInfo) -> Option<Value> {
        None
    }

    /// Does a field edited with this control hold the id of a person who can sign in (issue #432)? The owner picker of the Access
    /// panel offers such a field as the one that says who owns an item.
    fn holds_person(&self) -> bool {
        false
    }
}

/// What a format needs to show a value: the schema (for related items), the field, the value (never
/// null: the table draws a dash for that) and the format environment (the reader's language, time zone
/// and "now").
#[derive(Clone, Copy)]
pub struct Cell<'a> {
    pub schema: &'a Schema,
    pub f: &'a FieldInfo,
    pub v: &'a Value,
    pub env: &'a FormatEnv,
}

/// A format: how a value looks in a table cell, and as the tooltip of a cell that is cut short.
pub trait FormatView: Entry {
    /// The cell. A value the format cannot show is drawn as it is (`shared::plain_cell`).
    fn cell(&self, c: &Cell) -> Element;

    /// The cell with nothing of the value left out, whatever the options of the format say: what a person reads before they make the value live
    /// (issue #1936). A format that rounds a number or cuts a text writes all of it here.
    fn exact(&self, c: &Cell) -> Element {
        self.cell(c)
    }

    /// The entry of the components gallery.
    fn gallery(&self) -> Gallery;

    /// The full text of the cell: choices by their label, a related item by its title.
    fn title(&self, c: &Cell) -> String {
        spoken(c)
    }

    /// Does the cell write a moment as a day and a clock (true), or as a distance such as "3 months ago" that names neither (false)?
    /// A read-only field of a form writes a moment whole, with its zone (review 2 of issue #109).
    fn names_the_moment(&self) -> bool {
        true
    }

    /// The cell with the parts that match the terms of the search marked (issue #105); None when the format does not mark (its look is not
    /// text that can be cut up: a badge, a date, a number).
    fn marked(&self, _c: &Cell, _terms: &[String]) -> Option<Element> {
        None
    }
}

/// A relation as the views draw it: the collection it starts at, the one it relates to (empty while a form has not chosen
/// one), and the names the recipe needs (the field a link is stored in, the junction collection, the alias), empty when not given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RelationInfo {
    pub owner: String,
    pub field: String,
    pub target: String,
    pub junction: String,
    /// The key the junction collection gets when none is given (a many-to-many); empty: the one its two collections give.
    pub junction_default: String,
    /// What the collection it starts at calls the field that shows the other side (a one-to-many or many-to-many); empty
    /// when it gets none.
    pub alias: String,
    /// A one-to-one: must the field have a value?
    pub required: bool,
    /// A one-to-one: what happens to the link when the target is deleted (`SET NULL`, `CASCADE`, `RESTRICT`); empty: the
    /// default.
    pub on_delete: String,
}

/// What the form that defines a relation is given: the collection it starts at, the collections it may relate to as
/// (name, label), what has been typed and chosen so far, and what to call with the new state when a person changes it.
#[derive(Clone)]
pub struct DefineCtx {
    /// The label of the collection the relation starts at, for the words of the form.
    pub owner: String,
    pub targets: Vec<(String, String)>,
    pub draft: RelationInfo,
    pub onchange: EventHandler<RelationInfo>,
    pub testid: String,
}

/// The entry of the components gallery for a relation recipe: a sample relation and the collections to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct RelationGallery {
    pub info: RelationInfo,
    pub targets: Vec<(String, String)>,
}

impl RelationGallery {
    /// The sample relation `info`, with the collections `names` to choose from (each name is its own label).
    pub fn new(info: RelationInfo, names: &[&str]) -> RelationGallery {
        let targets = names
            .iter()
            .map(|n| (n.to_string(), n.to_string()))
            .collect();
        RelationGallery { info, targets }
    }
}

/// A relation recipe in the admin: the form that defines a relation and the diagram that shows one. The field editor, the data
/// model page and the relations card draw what the recipe of the relation they are given draws, so a new recipe needs no edit
/// there. The ids are those of `headla_core::model::recipes`.
pub trait RelationView: Entry {
    /// The form with the choices that define a relation (the other collection, and the names the recipe needs).
    fn define_form(&self, c: &DefineCtx) -> Element;

    /// What a person who cannot see the diagram hears.
    fn sentence(&self, r: &RelationInfo) -> String;

    /// The diagram of a relation, with the sentence as its text.
    fn diagram(&self, r: &RelationInfo) -> Element;

    /// The entry of the components gallery.
    fn gallery(&self) -> RelationGallery;
}
