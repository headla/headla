//! The fields Headla gives the collection `files` (issue #3): the one list of them, each with the name of its help text
//! (`field-help-<name>` in the catalogue), so a field cannot be added without saying which help it has, or that it has none.

use crate::model::{types, Field, FieldType};
use std::sync::OnceLock;

/// One of the fields, with the name of its help text (None: it needs no help).
type Own = (Field, Option<&'static str>);

fn field(
    name: &str,
    t: FieldType,
    help: Option<&'static str>,
    set: impl FnOnce(&mut Field),
) -> Own {
    let mut f = Field::new(name, t);
    set(&mut f);
    f.help_text = help
        .map(crate::i18n::builtin::system_help)
        .unwrap_or_default();
    (f, help)
}

/// Make `f` a field Headla fills in and a request cannot write.
fn known(f: &mut Field, kind: Option<&str>) {
    f.kind = kind.map(String::from);
    f.readonly = true;
}

/// Every field but the key, in order.
fn own() -> &'static [Own] {
    static OWN: OnceLock<Vec<Own>> = OnceLock::new();
    OWN.get_or_init(|| {
        let (string, integer) = (types::string::TYPE, types::integer::TYPE);
        let fact = |f: &mut Field| known(f, None);
        let (text, uuid, moment) = (types::text::TYPE, types::uuid::TYPE, types::date_time::TYPE);
        vec![
            field("title", string, Some("files-title"), |_| {}),
            field("filename", string, Some("files-filename"), |f| {
                f.required = true
            }),
            field("type", string, Some("files-type"), fact),
            field("size", integer, Some("files-size"), fact),
            field("width", integer, Some("files-pixels"), fact),
            field("height", integer, Some("files-pixels"), fact),
            field("checksum", string, Some("files-checksum"), fact),
            field("description", text, None, |_| {}),
            field("storage", uuid, Some("files-storage"), |f| {
                known(f, Some("uuid"));
                f.set_hidden(true);
            }),
            field("uploaded_by", string, Some("files-uploaded-by"), |f| {
                known(f, Some("user-created"))
            }),
            field("date_created", moment, None, |f| {
                known(f, Some("date-created"));
                f.format = Some("relative-date".into());
            }),
        ]
    })
}

/// The fields of the collection, each with the help Headla writes for it, so a reader gets it in their own language.
pub fn fields() -> Vec<Field> {
    own().iter().map(|(f, _)| f.clone()).collect()
}

/// The field `name` as Headla makes it, the key among them; None for a field a project added.
pub fn made(name: &str) -> Option<Field> {
    std::iter::once(Field::primary_key())
        .chain(fields())
        .find(|f| f.field == name)
}

/// The name of the help text Headla writes for `f`, a field of the collection. None for a field without one, and for a field a
/// person made under such a name: its type, or how it is filled in, is not that of Headla's (issue #1313).
pub fn help_name(f: &Field) -> Option<&'static str> {
    let like = |own: &Field| {
        (&own.field, own.field_type, &own.kind, own.readonly)
            == (&f.field, f.field_type, &f.kind, f.readonly)
    };
    own()
        .iter()
        .find(|(own, _)| like(own))
        .and_then(|(_, help)| *help)
}
