//! How the admin draws an icon: by a call of the icon helper `icon(name, size)`, under any name an import gives it, or by a component that
//! draws only an icon. The icon rules ([`crate::icon_buttons`], [`crate::pinned_icons`]) read a file through this module, so they see the
//! same icons (issues #1247 and #1392).

use crate::icon_buttons::scan::parts;

/// The components that draw only an icon; a unit test holds the list to the components of the admin.
pub const ICON_COMPONENTS: [&str; 5] = [
    "Lucide",
    "CollectionIcon",
    "CollectionTile",
    "HitIcon",
    "Arrow",
];

/// Does an icon start at `i`: a call of the helper as [`with_one_icon_call`] writes it, or one of [`ICON_COMPONENTS`]?
pub fn starts_icon(text: &str, i: usize) -> bool {
    let rest = &text[i..];
    let in_word = text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_');
    let component = |name: &&str| {
        rest.strip_prefix(*name)
            .is_some_and(|after| after.trim_start().starts_with('{'))
    };
    !in_word && (rest.starts_with("icons::icon(") || ICON_COMPONENTS.iter().any(component))
}

/// Does `text` draw an icon anywhere?
pub fn draws_icon(text: &str) -> bool {
    text.char_indices().any(|(i, _)| starts_icon(text, i))
}

/// The full paths a `use` tree imports, each with its ` as name` when it has one: `a::{b, c::d as e}` gives `a::b` and `a::c::d as e`.
fn imported(prefix: &str, tree: &str) -> Vec<String> {
    let tree = tree.trim();
    match tree.split_once('{') {
        Some((head, rest)) => parts(rest.strip_suffix('}').unwrap_or(rest))
            .iter()
            .flat_map(|part| imported(&format!("{prefix}{head}"), part))
            .collect(),
        None => vec![format!("{prefix}{tree}")],
    }
}

/// The module path of a source file inside its crate: `admin/src/components/icons/mod.rs` gives `components`, `icons`.
fn module_of(file: &str) -> Vec<&str> {
    let inside = file.split_once("/src/").map_or(file, |(_, inside)| inside);
    inside
        .trim_end_matches(".rs")
        .split('/')
        .filter(|part| *part != "mod")
        .collect()
}

/// `path` as seen from the crate's root when it starts with `super` or `self` in the module `module`; any other path as it is, without a
/// `self` at its end (`icons::{self}`).
fn absolute(module: &[&str], path: &str) -> String {
    let relative = path.starts_with("super::") || path.starts_with("self::");
    let mut at = if relative { module.to_vec() } else { vec![] };
    for part in path.split("::") {
        match part {
            "self" => {}
            "super" => {
                at.pop();
            }
            _ => at.push(part),
        }
    }
    at.join("::")
}

/// A name an import brings into a file (`*` for a glob) and the path it stands for.
struct Import {
    name: String,
    path: String,
}

/// The imports of `code`, a file whose module path is `module`.
fn imports(module: &[&str], code: &str) -> Vec<Import> {
    code.split("use ")
        .skip(1)
        .filter_map(|rest| rest.split_once(';'))
        .flat_map(|(tree, _)| imported("", tree))
        .map(|item| {
            let (path, alias) = item.split_once(" as ").unwrap_or((&item, ""));
            let path = absolute(module, path.trim());
            let last = path.rsplit("::").next().unwrap_or_default();
            let name = if alias.is_empty() { last } else { alias }.to_string();
            Import { name, path }
        })
        .collect()
}

/// `path` with its first name replaced by what that name was imported as: `i::icon` gives `crate::components::icons::icon`.
fn unaliased(imports: &[Import], path: &str) -> String {
    let (head, rest) = path.split_once("::").unwrap_or((path, ""));
    match imports.iter().find(|import| import.name == head) {
        Some(import) if !rest.is_empty() => format!("{}::{rest}", import.path),
        _ => path.to_string(),
    }
}

/// The modules that hold the icon helper: `components::icons`, `lucide` in it, and the file `icon` in that one.
const ICON_MODULES: [&str; 3] = ["icons", "lucide", "lucide::icon"];

/// Is the path the icon helper, or a glob of a module that holds it?
fn is_helper(path: &str) -> bool {
    let Some((module, item)) = path.rsplit_once("::") else {
        return false;
    };
    let in_module = |name: &&str| {
        module
            .strip_suffix(*name)
            .is_some_and(|before| before.is_empty() || before.ends_with("::"))
    };
    ["icon", "*"].contains(&item) && ICON_MODULES.iter().any(in_module)
}

/// The names by which a file calls the helper without a path.
fn helper_names(imports: &[Import]) -> Vec<&str> {
    imports
        .iter()
        .filter(|import| is_helper(&unaliased(imports, &import.path)))
        .map(|import| match import.name.as_str() {
            "*" => "icon",
            name => name,
        })
        .collect()
}

/// The code of the file `file` with every call of the icon helper written `icons::icon(`, the one form the icon rules look for: a call by
/// its imported name (also `icon as draw`), by a longer path, through an alias of its module or by a `super::` path. No line moves.
pub fn with_one_icon_call(file: &str, code: &str) -> String {
    let module = module_of(file);
    let imports = imports(&module, code);
    let names = helper_names(&imports);
    let (mut out, mut from) = (String::with_capacity(code.len()), 0);
    for (at, _) in code.match_indices('(') {
        let path = code[..at]
            .rsplit(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
            .next()
            .unwrap_or_default();
        let start = at - path.len();
        let called = match path.contains("::") {
            true => is_helper(&unaliased(&imports, &absolute(&module, path))),
            false => names.contains(&path) && !code[..start].ends_with('.'),
        };
        if called {
            out += &code[from..start];
            out += "icons::icon";
            from = at;
        }
    }
    out + &code[from..]
}
