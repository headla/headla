//! The reference pages of the two registries, written from the registries themselves: `docs/reference/
//! controls.md` and `docs/reference/formats.md` have one heading for every id with what the entry is, the
//! data types it fits, where it is the default, and its options with their inputs and defaults. A test
//! compares the checked-in pages with these texts, so a page can neither miss an entry nor be edited
//! by hand; `bless` rewrites them.

use headla_core::presentation::{controls, formats, FieldCtx, Meta, OptionKind, OptionSpec};
use headla_core::FieldType;
use serde_json::Value;

/// What an input for an option is, in words.
fn input(kind: OptionKind) -> String {
    match kind {
        OptionKind::Text => "text".into(),
        OptionKind::Int => "whole number".into(),
        OptionKind::Number => "number".into(),
        OptionKind::Bool(_) => "switch".into(),
        OptionKind::Pick(list) => format!(
            "one of {}",
            list.iter()
                .map(|w| format!("`{w}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        OptionKind::List => "words, separated by commas".into(),
        OptionKind::Colors => "a colour of the palette for each choice".into(),
    }
}

/// The table of options: key, label, input and the default the checks fill in.
fn options_table(options: &[OptionSpec], defaults: &Value) -> String {
    if options.is_empty() {
        return "No options.\n".into();
    }
    let mut out = String::from("| Option | Label | Input | Default |\n|---|---|---|---|\n");
    for spec in options {
        let default = serde_json::to_string(&defaults[spec.key]).unwrap_or_default();
        out.push_str(&format!(
            "| `{}` | {} | {} | `{default}` |\n",
            spec.key,
            spec.label,
            input(spec.kind)
        ));
    }
    out
}

/// The types as a list of code words.
fn type_list(types: &[FieldType]) -> String {
    types
        .iter()
        .map(|t| format!("`{}`", t.api_name()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The section of one entry.
fn section(
    id: &str,
    meta: Meta,
    types: &[FieldType],
    default_in: &[String],
    notes: &[&str],
    table: &str,
) -> String {
    let mut out = format!("## {id}\n\n**{}**. {}\n\n", meta.label, meta.description);
    out.push_str(&format!(
        "* Icon: `{}`\n* Data types: {}\n",
        meta.icon,
        type_list(types)
    ));
    if default_in.is_empty() {
        out.push_str("* Default: never; it is chosen.\n");
    } else {
        out.push_str(&format!("* Default for: {}\n", default_in.join(", ")));
    }
    for note in notes {
        out.push_str(&format!("* {note}\n"));
    }
    out.push_str(&format!("\n{table}\n"));
    out
}

/// The types (and "with choices") for which `id` is what a field without a setting gets.
fn defaults_of(id: &str, pick: impl Fn(FieldType, bool) -> &'static str) -> Vec<String> {
    let mut out = vec![];
    for t in headla_core::model::types::shared()
        .all()
        .iter()
        .map(|t| t.field_type())
    {
        for choices in [false, true] {
            if pick(t, choices) == id && !(choices && pick(t, false) == id) {
                let name = t.api_name();
                out.push(if choices {
                    format!("`{name}` with choices")
                } else {
                    format!("`{name}`")
                });
            }
        }
    }
    out
}

/// `docs/reference/controls.md`.
pub fn controls_page() -> String {
    let mut out = String::from(
        "# Controls\n\nGenerated from the control registry (`crates/core/src/presentation/controls`): do not edit by hand.\nA control is how the value of a field is edited in the item form; see [controls-and-formats.md](../controls-and-formats.md).\nRun `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing a control.\n\n",
    );
    for c in controls::shared().all() {
        let field = FieldCtx {
            field_type: c.types()[0],
            choices: &[],
        };
        let defaults = controls::rules_shared()
            .get(c.id())
            .and_then(|r| r.normalize(&Value::Null, &field).ok())
            .unwrap_or_default();
        let mut notes = vec![];
        if c.needs_choices() {
            notes.push("It picks from the choices of the field, so the field needs some.");
        }
        if c.is_list() {
            notes.push("The stored value is a list of words.");
        }
        let default_in = defaults_of(c.id(), |t, h| controls::default_for(t, h).id());
        out.push_str(&section(
            c.id(),
            c.meta(),
            c.types(),
            &default_in,
            &notes,
            &options_table(c.options(), &defaults),
        ));
    }
    out
}

/// `docs/reference/formats.md`.
pub fn formats_page() -> String {
    let mut out = String::from(
        "# Formats\n\nGenerated from the format registry (`crates/core/src/presentation/formats`): do not edit by hand.\nA format is how the value of a field is shown in tables and relation pickers; see [controls-and-formats.md](../controls-and-formats.md).\nRun `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing a format.\n\n",
    );
    for f in formats::shared().all() {
        let field = FieldCtx {
            field_type: f.types()[0],
            choices: &[],
        };
        let defaults = formats::rules_shared()
            .get(f.id())
            .and_then(|r| r.normalize(&Value::Null, &field).ok())
            .unwrap_or_default();
        let default_in = defaults_of(f.id(), |t, h| formats::default_for(t, h).id());
        out.push_str(&section(
            f.id(),
            f.meta(),
            f.types(),
            &default_in,
            &[],
            &options_table(f.options(), &defaults),
        ));
    }
    out
}

/// `docs/reference/relations.md`: the relation recipes (the ways to relate two collections), one heading for each, and the
/// stored relation kinds they are made of.
pub fn relations_page() -> String {
    use headla_core::model::recipes;
    use headla_core::model::relations::{self, Phase, Shape};
    let mut out = String::from(
        "# Relations\n\nGenerated from the relation recipe registry (`crates/core/src/model/recipes`) and the relation kind registry (`crates/core/src/model/relations`): do not edit by hand.\nA recipe is a way a person relates two collections in the data model editor; its form and diagram are in `admin/src/presentation/relations`. A relation kind is how a field is stored; its SQL is the module of the same name in `crates/db/src/repositories/model/relations`.\nRun `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing either.\n\n## Recipes\n\n",
    );
    for r in recipes::shared().all() {
        let meta = r.meta();
        let changes = if r.adds_field_to_owner() {
            "a field of the collection it starts at"
        } else {
            "a field of the other collection, or a junction collection"
        };
        out.push_str(&format!(
            "### {}\n\n**{}**. {}\n\n* Icon: `{}`\n* Changes: {changes}\n\n",
            r.id(),
            meta.label,
            meta.description,
            meta.icon,
        ));
    }
    out.push_str("## Kinds\n\n");
    for k in relations::shared().all() {
        let meta = k.meta();
        let shape = match k.shape() {
            Shape::One => "one target",
            Shape::Many => "a list of targets",
        };
        let phase = match k.phase() {
            Phase::BeforeParent => {
                "before the item that holds the field (the item needs their keys)"
            }
            Phase::AfterParent => "after the item that holds the field (they need its key)",
        };
        out.push_str(&format!(
            "### {}\n\n**{}**. {}\n\n* Icon: `{}`\n* A field holds: {shape}\n* When the target is deleted: {}\n* Default control: `{}`; default format: `{}`\n* A nested change is written {phase}\n\n",
            k.id(),
            meta.label,
            meta.description,
            meta.icon,
            k.delete_rule().label(),
            k.default_control(),
            k.default_format(),
        ));
    }
    out
}

/// `docs/reference/events.md`: the event catalogue, one heading for each event.
pub fn events_page() -> String {
    let mut out = String::from(
        "# Events\n\nGenerated from the event catalogue (`headla_core::event_catalogue`, listed by each domain in `core/src/<domain>/events.rs`): do not edit by hand.\nAn event is what a service says happened, after a change was committed; see [jobs.md](../jobs.md).\nRun `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing an event.\n\n",
    );
    for e in headla_core::event_catalogue() {
        let data: Vec<String> = e.data.iter().map(|k| format!("`{k}`")).collect();
        out.push_str(&format!(
            "## {}\n\n{}\n\n* Data: {}\n* Published by: `{}`\n\n",
            e.name,
            e.about,
            data.join(", "),
            e.publisher
        ));
    }
    out
}

/// `docs/reference/access-rules.md`: every filter operator and every rule variable, with its label and one example.
pub fn access_rules_page() -> String {
    let mut out = String::from(
        "# Access rules: operators and variables\n\nGenerated from the operator registry and the variable registry of `headla-core` (`items/filter/operators/`, `items/filter/variables/`): do not edit by hand.\nRun `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing an entry.\n\n\
         A rule is a filter, written as in [queries.md](../queries.md): an object with a field name and, under it, an operator and a value.\n\
         `{\"status\": {\"_eq\": \"draft\"}}` keeps the items whose `status` equals `draft`.\n\
         Several fields in one object all have to match; `_and` and `_or` take a list of filters.\n\
         A value can be a variable, an object with `_fn`: `{\"_fn\": \"auth.uid\"}` is the signed-in person.\n\
         How a rule limits a role is in [permissions.md](../permissions.md#rules-for-rows); the field types that `auth.uid`, `auth.role` and `auth.person` fit, what `offset` accepts and the time zone of `today` are in the guide, section [Access control](../guide.md#access-control). The examples use the fields `status` (text), `views` (whole number), `seen` (date and time) and `code` (a UUID).\n\n## Operators\n\n",
    );
    for o in headla_core::items::operators::shared().all() {
        let meta = o.meta();
        out.push_str(&format!(
            "### `{}`\n\n**{}**. {}\n\n```json\n{}\n```\n\n",
            o.id(),
            meta.label,
            meta.value.about(),
            meta.example
        ));
    }
    out.push_str("## Variables\n\n");
    for v in headla_core::items::variables::shared().all() {
        out.push_str(&format!(
            "### `{}`\n\n**{}**. {}\n\n```json\n{}\n```\n\n",
            v.id(),
            v.label(),
            variable_notes(*v),
            v.example()
        ));
    }
    out
}

/// What a person has to know about how a variable behaves, as one sentence.
fn variable_notes(v: &dyn headla_core::items::variables::VariableSpec) -> String {
    let mut notes = vec![match v.kind() {
        headla_core::items::variables::VariableKind::One => "One value.",
        headla_core::items::variables::VariableKind::List => {
            "A list: only `_in` and `_not_in` take it."
        }
    }];
    if v.is_about_the_signed_in_person() {
        notes.push("It is about the signed-in person, so an API token, which is no person, matches nothing.");
    }
    if v.moves_with_time() {
        notes.push("Its value moves with the time.");
    }
    notes.join(" ")
}
