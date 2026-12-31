//! The table of ID types in `docs/data-model.md`, written from the ID type registry (issue #975): one row for each id with its name
//! in the admin (the English text of the admin), what the key is and what it shows of an item. The table sits between two markers
//! of the page; a test compares it with this text, and `bless` rewrites it, so a new ID type never needs an edit to the page by hand.
//! The name in the admin comes from the admin registry (`admin/src/features/model/id_types/`): the locale line its module names.
//! An ID type with no admin module or no such line fails the table instead of giving a row with an empty name (review of #975).

use crate::registries::entries;
use crate::source_scan::root;
use headla_core::model::id_types;

/// The line that opens the generated table.
pub const BEGIN: &str = "<!-- id-types:begin (generated from the ID type registry; run the bless test of crates/arch/tests/registries.rs) -->";
/// The line that closes the generated table.
pub const END: &str = "<!-- id-types:end -->";

/// The folder of the admin registry of ID types (`admin/src/features/model/id_types/`), one module per ID type.
pub const ADMIN_DIR: &str = "admin/src/features/model/id_types";

/// The body of `fn name` in `module`, from its opening brace to the brace that closes it; None when there is no whole one.
fn name_body(module: &str) -> Option<&str> {
    let rest = &module[module.find("fn name(")?..];
    let body = &rest[rest.find('{')?..];
    let mut depth = 0_usize;
    for (at, c) in body.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 1 => return Some(&body[..at]),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The locale key the admin module names its ID type by: the first `t!("…")` in the body of its `fn name`. None when that body
/// has none, whatever the functions after it hold (review of #1049).
fn label_key(module: &str) -> Option<&str> {
    let body = name_body(module)?;
    let key = &body[body.find("t!(\"")? + 4..];
    Some(&key[..key.find('"')?])
}

/// The English text of the line `key` of the locale; None when the locale has no such line or it is empty.
fn locale_line<'a>(locale: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key} = ");
    locale
        .lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// The name in the admin of the ID type `id`: the locale line its admin module names. Err names the id and what is missing.
fn admin_name<'a>(
    admin: &'a [(String, String)],
    locale: &'a str,
    id: &str,
) -> Result<&'a str, String> {
    let (_, module) = admin
        .iter()
        .find(|(a, _)| a == id)
        .ok_or_else(|| format!("ID type `{id}` has no admin module in {ADMIN_DIR}"))?;
    let key = label_key(module).ok_or_else(|| {
        format!("the admin module of ID type `{id}` names no locale line in `fn name`")
    })?;
    locale_line(locale, key)
        .ok_or_else(|| format!("ID type `{id}` has no line `{key}` in admin/locales/en.ftl"))
}

/// The table: a header and one row for each ID type of the registry, in the order of the registry. `admin` holds the modules
/// of the admin registry as (id, text). Err lists every ID type without an admin module or name, and every admin module
/// that is not an ID type of the registry, so no row is written with an empty name.
pub fn table(admin: &[(String, String)], locale: &str) -> Result<String, String> {
    let mut out = String::from(
        "| ID type | Name in the admin | Key | What it shows of an item |\n|---|---|---|---|\n",
    );
    let mut problems = vec![];
    for spec in id_types::shared().all() {
        match admin_name(admin, locale, spec.id()) {
            Ok(name) => out.push_str(&format!(
                "| `{}` | {name} | {} | {} |\n",
                spec.id(),
                spec.key_description(),
                spec.shows(),
            )),
            Err(problem) => problems.push(problem),
        }
    }
    for (id, _) in admin
        .iter()
        .filter(|(id, _)| id_types::shared().get(id).is_none())
    {
        problems.push(format!(
            "the admin module `{id}` in {ADMIN_DIR} is not an ID type of the registry"
        ));
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems.join("\n"))
    }
}

/// The table of the real tree: the admin modules of [`ADMIN_DIR`] and `admin/locales/en.ftl`.
pub fn table_of_tree() -> Result<String, String> {
    let locale = std::fs::read_to_string(root().join("admin/locales/en.ftl"))
        .map_err(|e| format!("admin/locales/en.ftl: {e}"))?;
    table(&entries(&root().join(ADMIN_DIR)), &locale)
}

/// Where the text between the markers starts and ends in `doc`; None when a marker is missing.
fn span(doc: &str) -> Option<(usize, usize)> {
    let begin = doc.find(BEGIN)? + BEGIN.len();
    let start = begin + (doc[begin..].len() - doc[begin..].trim_start_matches('\n').len());
    let end = begin + doc[begin..].find(END)?;
    Some((start, end))
}

/// The text of `doc` between the two markers, without the marker lines; None when a marker is missing.
pub fn marked(doc: &str) -> Option<&str> {
    let (start, end) = span(doc)?;
    Some(&doc[start..end])
}

/// `doc` with the text between the markers replaced by `table`, spliced at the markers' own offsets; None when a marker is
/// missing.
pub fn spliced(doc: &str, table: &str) -> Option<String> {
    let (start, end) = span(doc)?;
    Some(format!("{}{table}{}", &doc[..start], &doc[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An admin module of the ID type `id` whose name is the locale line `key`, as the files of the admin folder read.
    fn module(id: &str, key: &str) -> (String, String) {
        let text = format!(
            "impl IdTypeView for X {{\n    fn name(&self) -> String {{\n        t!(\"{key}\")\n    }}\n}}\n"
        );
        (id.to_string(), text)
    }

    /// An admin module for each ID type of the registry, each named by its usual locale line.
    fn every_module() -> Vec<(String, String)> {
        id_types::shared()
            .ids()
            .map(|id| module(id, &format!("model-model-id-type-{id}")))
            .collect()
    }

    #[test]
    fn the_text_between_the_markers_is_replaced_and_the_rest_stays() {
        let doc = format!("before\n{BEGIN}\nold\n{END}\nafter\n");
        assert_eq!(marked(&doc), Some("old\n"));
        let new = spliced(&doc, "new\n");
        assert_eq!(new, Some(format!("before\n{BEGIN}\nnew\n{END}\nafter\n")));
        assert_eq!(marked("no markers"), None);
        assert_eq!(spliced("no markers", "x"), None);
        // Review of #975: empty markers get the table between them, not at the top of the page.
        let empty = format!("before\n{BEGIN}\n{END}\nafter\n");
        assert_eq!(
            spliced(&empty, "new\n"),
            Some(format!("before\n{BEGIN}\nnew\n{END}\nafter\n"))
        );
        // Review of #975: the same text earlier in the page stays; only the text between the markers changes.
        let twice = format!("old\n{BEGIN}\nold\n{END}\nafter\n");
        assert_eq!(
            spliced(&twice, "new\n"),
            Some(format!("old\n{BEGIN}\nnew\n{END}\nafter\n"))
        );
    }

    #[test]
    fn a_row_has_the_id_the_admin_name_and_the_two_lines_of_its_entry() {
        let mut admin = every_module();
        admin.retain(|(id, _)| id != "number");
        admin.push(module("number", "my-number-label"));
        let locale = "my-number-label = Number (1, 2, 3)\nmodel-model-id-type-uuid4 = Random code\n\
             model-model-id-type-uuid7 = Time-ordered code\nmodel-model-id-type-text = Text you type\n";
        let table = table(&admin, locale).unwrap_or_else(|e| panic!("{e}"));
        let row = table.lines().find(|l| l.starts_with("| `number`"));
        // The whole row: the label the admin entry names, then `key_description()` and `shows()` (review of #975).
        assert_eq!(
            row,
            Some("| `number` | Number (1, 2, 3) | `1, 2, 3` from a counter (`bigserial`) | how many items there are |"),
            "{table}"
        );
        // The `text` row in the words of #975's design (review of #975).
        let text = table.lines().find(|l| l.starts_with("| `text`"));
        assert_eq!(
            text,
            Some("| `text` | Text you type | a key the person types (1 to 64 letters, digits, `-` or `_`, starting with a letter; unique; never changes) | what the person writes in it |"),
            "{table}"
        );
    }

    // Closest test: `a_row_has_the_id_the_admin_name_and_the_two_lines_of_its_entry`. It proves a table that can be written;
    // these cases must refuse to write one, so they cannot share its assertions (review of #975).
    #[test]
    fn a_missing_admin_module_or_admin_name_is_named_and_no_table_is_written() {
        let locale = "model-model-id-type-number = N\nmodel-model-id-type-uuid4 = U4\nmodel-model-id-type-uuid7 = U7\n";
        let missing_line = table(&every_module(), locale);
        assert!(
            missing_line
                .as_ref()
                .is_err_and(|e| e.contains("`text`") && e.contains("model-model-id-type-text")),
            "{missing_line:?}"
        );
        let full = format!("{locale}model-model-id-type-text = T\n");
        let mut admin = every_module();
        admin.retain(|(id, _)| id != "uuid7");
        let no_module = table(&admin, &full);
        assert!(
            no_module.as_ref().is_err_and(|e| e.contains("`uuid7`")),
            "{no_module:?}"
        );
        let mut extra = every_module();
        extra.push(module("ghost", "model-model-id-type-number"));
        let too_much = table(&extra, &full);
        assert!(
            too_much.as_ref().is_err_and(|e| e.contains("`ghost`")),
            "{too_much:?}"
        );
        // `fn help` follows `fn name` in every admin module: its line, which the locale has, is never taken as the name
        // (review of #1049).
        let full = format!("{full}model-model-id-type-number-help = Counts up\n");
        for body in ["String::new()", "t!(\n            KEY\n        )"] {
            let mut no_t = every_module();
            no_t.retain(|(id, _)| id != "number");
            no_t.push((
                "number".into(),
                format!(
                    "    fn name(&self) -> String {{\n        {body}\n    }}\n\n    fn help(&self) -> String {{\n        t!(\"model-model-id-type-number-help\")\n    }}\n"
                ),
            ));
            let no_name = table(&no_t, &full);
            assert!(
                no_name.as_ref().is_err_and(|e| e.contains("`number`")),
                "{no_name:?}"
            );
        }
        assert!(table(&every_module(), &full).is_ok());
    }
}
