//! Enum rules: a family that comes in kinds is a registry, not an enum or an id that other files match. The
//! `Control` and `Format` enums are gone (a field stores the id of its control and format, and the
//! registries in `headla-core` hold the rules), so nothing may bring them back.

/// True when `text` names `name::` (the enum's variants) outside a comment, not glued to a longer name
/// (`CaptureScreenshotFormat::Png` is not `Format::`).
fn names_variants(text: &str, name: &str) -> bool {
    names_path(text, name, |_| true)
}

/// True when `text` names `name::` outside a comment, not glued to a longer name, with `after` true of the first letter
/// after the two colons (shared by [`names_variants`] and [`names_a_variant`]).
fn names_path(text: &str, name: &str, after: impl Fn(Option<char>) -> bool) -> bool {
    let needle = format!("{name}::");
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .any(|line| {
            line.match_indices(&needle).any(|(at, _)| {
                let before = line[..at].chars().next_back();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    && after(line[at + needle.len()..].chars().next())
            })
        })
}

/// Files that name a variant of the removed `Control` or `Format` enum.
pub fn removed_enums(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .flat_map(|(path, text)| {
            ["Control", "Format"]
                .into_iter()
                .filter(|name| names_variants(text, name))
                .map(move |name| format!("{path}: {name}::"))
        })
        .filter(|entry| !entry.starts_with("crates/arch/"))
        .collect()
}

/// The admin looks a control or a format up in its registry; it does not match its id. Lines outside
/// `admin/src/presentation/` that `match` on, or compare, the control or the format of a field
/// (`match f.control.as_str()`, `f.format == "badge"`).
pub fn ids_matched_outside_the_registry(sources: &[(String, String)]) -> Vec<String> {
    let compares = [".control ==", ".control !=", ".format ==", ".format !="];
    let matches = [
        ".control.as_str()",
        ".format.as_str()",
        ".control {",
        ".format {",
    ];
    let mut out = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/src/") || path.starts_with("admin/src/presentation/") {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            let code = line.trim_start();
            let matched = code.contains("match ") && matches.iter().any(|m| code.contains(m));
            if !code.starts_with("//") && (matched || compares.iter().any(|c| code.contains(c))) {
                out.push(format!("{path}:{}", n + 1));
            }
        }
    }
    out
}

/// Like [`names_variants`], but only a variant (`FieldType::M2o`), not a function (`FieldType::from_api`): the
/// name after the two colons starts with a capital letter.
fn names_a_variant(text: &str, name: &str) -> bool {
    names_path(text, name, |c| c.is_some_and(|c| c.is_ascii_uppercase()))
}

/// Is `path` a place where `FieldType::` may be written: the type folders of `core` and `db`, tests and
/// benchmarks, and this crate (which plants violations as text)?
fn may_name_field_types(path: &str) -> bool {
    path.starts_with("crates/core/src/model/types/")
        || path.starts_with("crates/db/src/query/types/")
        || path.starts_with("crates/arch/")
        || path.ends_with("_tests.rs")
        || path.ends_with("/tests.rs")
        || path.ends_with("test_support.rs")
        || path.contains("/tests/")
        || path.contains("/benches/")
}

/// Files that write `FieldType::` outside the type folders and outside tests. A field type is a closed enum, but
/// what each type does is in its module (`core/src/model/types/<id>.rs` and `db/src/query/types/<id>.rs`); other
/// code asks the type (`api_name`, `is_relation`, `spec`) instead of matching it. The tests at the end of a
/// file (after `#[cfg(test)]`) may name the variants.
pub fn field_types_named_outside_the_type_folders(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(path, _)| !may_name_field_types(path))
        .filter(|(_, text)| {
            let code = text.split("#[cfg(test)]").next().unwrap_or(text);
            names_a_variant(code, "FieldType")
        })
        .map(|(path, _)| path.clone())
        .collect()
}

/// Is `path` a place where one kind of key may be named: the key kind folders of `core` and `db`, the per-type files of the ID
/// types of `core` (each names the kind of key it holds; not the registry code in `id_types/mod.rs`, issue #1047), tests and
/// benchmarks, and this crate (which plants violations as text)?
fn may_name_key_kinds(path: &str) -> bool {
    let id_type_file = path
        .strip_prefix("crates/core/src/model/id_types/")
        .is_some_and(|name| name != "mod.rs" && !name.contains('/'));
    [
        "crates/core/src/model/key_kinds/",
        "crates/db/src/query/key_kinds/",
        "crates/arch/",
    ]
    .iter()
    .any(|p| path.starts_with(p))
        || id_type_file
        || path.ends_with("_tests.rs")
        || path.ends_with("/tests.rs")
        || path.contains("/tests/")
        || path.contains("/benches/")
}

/// Does `code` name the module of one kind (`key_kinds::uuid::ENTRY`), not a function of the registry (`key_kinds::shared()`)?
fn names_a_kind_module(code: &str) -> bool {
    code.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .any(|line| {
            line.match_indices("key_kinds::").any(|(at, needle)| {
                let rest = &line[at + needle.len()..];
                let name_end = rest
                    .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
                    .unwrap_or(rest.len());
                name_end > 0 && rest[name_end..].starts_with("::")
            })
        })
}

/// The ids of the kinds of key: the names of the kind modules in the key kind folders of `core` and `db` (`uuid`, `number`).
fn key_kind_ids(sources: &[(String, String)]) -> Vec<String> {
    let mut ids: Vec<String> = sources
        .iter()
        .filter_map(|(path, _)| {
            [
                "crates/core/src/model/key_kinds/",
                "crates/db/src/query/key_kinds/",
            ]
            .iter()
            .find_map(|folder| path.strip_prefix(folder))
        })
        .filter_map(|name| name.strip_suffix(".rs"))
        .filter(|id| *id != "mod" && !id.ends_with("_tests") && !id.contains('/'))
        .map(str::to_string)
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// `code` without its comment lines.
fn without_comments(code: &str) -> String {
    code.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Does `code` bring the module of one kind in by name (`use …::key_kinds::uuid;`, `key_kinds::{number, uuid}`,
/// `key_kinds::uuid as u`) or every kind module at once (`key_kinds::*`)?
fn imports_a_kind_module(code: &str, ids: &[String]) -> bool {
    let is_kind = |item: &str| {
        let name = item
            .trim()
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .next();
        name.is_some_and(|n| ids.iter().any(|id| id == n))
    };
    code.match_indices("key_kinds::").any(|(at, needle)| {
        let rest = &code[at + needle.len()..];
        match rest.strip_prefix('{') {
            Some(group) => group
                .split('}')
                .next()
                .unwrap_or("")
                .split(',')
                .any(is_kind),
            None => rest.starts_with('*') || is_kind(rest),
        }
    })
}

/// Does `code` pick out one kind by its quoted id: an id compared with the id of something (`kind.id() == "number"`, also over
/// several lines or the other way round), matched (`match kind.id() { "uuid" => … }`), or looked up (`KeyKind::named("uuid")`,
/// issue #1047)? `code` is read with its whitespace folded, so a line break changes nothing.
fn matches_a_kind_id(code: &str, ids: &[String]) -> bool {
    let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let quoted: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    let names_an_id = |text: &str| quoted.iter().any(|q| text.contains(q.as_str()));
    let looked_up = flat.match_indices("KeyKind::named(").any(|(at, needle)| {
        let arg = flat[at + needle.len()..].trim_start();
        quoted.iter().any(|q| arg.starts_with(q.as_str()))
    });
    looked_up || compares_an_id(&flat, &quoted) || matched_on_an_id(&flat, names_an_id)
}

/// Is a quoted id in `quoted` part of a statement of `flat` that compares the id of something (`.id()` with `==`, `!=` or
/// `matches!`)? A statement ends at `;`, `{` or `}`.
fn compares_an_id(flat: &str, quoted: &[String]) -> bool {
    let ends = [';', '{', '}'];
    quoted.iter().any(|q| {
        flat.match_indices(q.as_str()).any(|(at, _)| {
            let start = flat[..at].rfind(ends).map_or(0, |i| i + 1);
            let end = flat[at..].find(ends).map_or(flat.len(), |i| at + i);
            let statement = &flat[start..end];
            statement.contains(".id()")
                && ["==", "!=", "matches!"]
                    .iter()
                    .any(|op| statement.contains(op))
        })
    })
}

/// Does a `match` on the id of something (`match kind.id() {`) in `flat` have an arm that `names_an_id`?
fn matched_on_an_id(flat: &str, names_an_id: impl Fn(&str) -> bool) -> bool {
    flat.match_indices("match ").any(|(at, _)| {
        let Some(open) = flat[at..].find('{').map(|i| at + i) else {
            return false;
        };
        if !flat[at..open].contains(".id()") {
            return false;
        }
        let mut depth = 0i32;
        let close = flat[open..].char_indices().find_map(|(i, c)| {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            (depth == 0).then_some(open + i)
        });
        names_an_id(&flat[open..close.unwrap_or(flat.len())])
    })
}

/// Files that pick out one kind of key outside its modules and outside tests (issue #976): a variant of a `KeyKind` enum
/// (`KeyKind::Uuid`, so a `match` over the kinds), the module of one kind (`key_kinds::uuid::`, or brought in by a `use`),
/// or the id of one kind compared or matched (`kind.id() == "number"`). What a kind does is in its module
/// (`core/src/model/key_kinds/<id>.rs` and `db/src/query/key_kinds/<id>.rs`); other code asks the kind instead. The tests
/// at the end of a file (after `#[cfg(test)]`) may name the kinds. The kind ids are the names of the kind modules.
pub fn key_kinds_named_outside_their_modules(sources: &[(String, String)]) -> Vec<String> {
    let ids = key_kind_ids(sources);
    sources
        .iter()
        .filter(|(path, _)| !may_name_key_kinds(path))
        .filter(|(_, text)| {
            let code = without_comments(text.split("#[cfg(test)]").next().unwrap_or(text));
            names_a_variant(&code, "KeyKind")
                || names_a_kind_module(&code)
                || imports_a_kind_module(&code, &ids)
                || matches_a_kind_id(&code, &ids)
        })
        .map(|(path, _)| path.clone())
        .collect()
}
