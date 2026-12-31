//! Join the stylesheet of the admin from its files. `admin/styles/order.txt` lists the files in the order of
//! the cascade (a line `<folder>/*` stands for the files of that folder that no other line names, in name order); the result is the one `headla.css` the server serves. The two files in `tokens/` hold only
//! declarations and are wrapped here: the light tokens in `:root`, the dark tokens twice, in
//! `:root[data-theme="dark"]` (the theme is set) and in the media query `prefers-color-scheme: dark` for a
//! theme that is not set ("system", the default) or not set to light. So the dark colours are written once.
//! Comments and blank lines are left out of the result: they are for the people who edit `admin/styles`, and they were half
//! of what every browser downloaded (issue #451).

use std::fs;
use std::path::Path;

#[cfg(test)]
#[path = "styles_tests.rs"]
mod tests;

/// The file of the light tokens and the file of the dark tokens, as they are named in `order.txt`.
pub const LIGHT: &str = "tokens/light.css";
pub const DARK: &str = "tokens/dark.css";

/// The files named in `order.txt`, in order (blank lines and `#` comments are not files).
pub fn order(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Indent every non-empty line of `text` by `by` spaces.
fn indented(text: &str, by: usize) -> String {
    let pad = " ".repeat(by);
    text.lines()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Read past the rest of a comment whose `/*` is already read, up to and with its `*/` (or to the end of the text).
fn skip_comment(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    let mut last = ' ';
    for d in chars.by_ref() {
        if last == '*' && d == '/' {
            break;
        }
        last = d;
    }
}

/// `text` without its `/* … */` comments (text in quotes is kept as it is; a comment between two non-space characters
/// leaves one space), without trailing spaces and without blank lines.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                out.push(c);
                if c == '\\' {
                    out.extend(chars.next());
                } else if c == q {
                    quote = None;
                }
            }
            None if c == '/' && chars.peek() == Some(&'*') => {
                chars.next();
                skip_comment(&mut chars);
                // In CSS a comment separates tokens (`1px/**/2px` is two values), so one space takes its place
                // between two non-space characters.
                let before = out.chars().last().is_some_and(|b| !b.is_whitespace());
                let after = chars.peek().is_some_and(|a| !a.is_whitespace());
                if before && after {
                    out.push(' ');
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                }
                out.push(c);
            }
        }
    }
    let lines: Vec<&str> = out
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    lines.join("\n")
}

/// The text of one file of the stylesheet, without comments, wrapped when it is a token file.
fn piece(name: &str, text: &str) -> String {
    let text = without_comments(text);
    let body = text.as_str();
    match name {
        LIGHT => format!(":root {{\n{}\n}}\n", indented(body, 2)),
        DARK => format!(
            ":root[data-theme=\"dark\"] {{\n{}\n}}\n@media (prefers-color-scheme: dark) {{\n  :root:not([data-theme=\"light\"]) {{\n{}\n  }}\n}}\n",
            indented(body, 2),
            indented(body, 4)
        ),
        _ => format!("{body}\n"),
    }
}

/// The end of a line of `order.txt` that names a folder: `features/*` stands for every `.css` file under `features/` that
/// no other line names, in name order, at the place of the line (issue #297: a new stylesheet there edits no list).
pub const FOLDER_LINE: &str = "/*";

/// The files of `order.txt` (its `lines`) in the order of the cascade, with every folder line replaced by the files it stands for.
fn expanded(dir: &Path, lines: &[String]) -> Result<Vec<String>, String> {
    let named: Vec<String> = lines
        .iter()
        .filter(|l| !l.ends_with(FOLDER_LINE))
        .cloned()
        .collect();
    let mut out = vec![];
    for line in lines {
        match line.strip_suffix(FOLDER_LINE) {
            Some(folder) => out.extend(unlisted(dir, &dir.join(folder), &named)?),
            None => out.push(line.clone()),
        }
    }
    Ok(out)
}

/// The stylesheet: the files of `order.txt` in `dir` joined in order. An error names a file that is
/// missing, a folder line whose folder is missing, or a `.css` file under `dir` that `order.txt` does not
/// list (it would be left out).
pub fn join(dir: &Path) -> Result<String, String> {
    let list = fs::read_to_string(dir.join("order.txt"))
        .map_err(|e| format!("cannot read {}: {e}", dir.join("order.txt").display()))?;
    let names = expanded(dir, &order(&list))?;
    let mut out = String::from(
        "/* Headla admin styles. Generated from admin/styles by headla-registry-build (the order is admin/styles/order.txt); do not edit. */\n",
    );
    for name in &names {
        let text = fs::read_to_string(dir.join(name))
            .map_err(|e| format!("cannot read {}: {e}", dir.join(name).display()))?;
        out.push_str(&piece(name, &text));
    }
    let left_out = unlisted(dir, dir, &names)?;
    if left_out.is_empty() {
        Ok(out)
    } else {
        Err(format!("not in order.txt: {}", left_out.join(", ")))
    }
}

/// The `.css` files under `dir` (relative to `base`) that are not in `names`.
fn unlisted(base: &Path, dir: &Path, names: &[String]) -> Result<Vec<String>, String> {
    let read = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut found = vec![];
    for item in read.flatten() {
        let path = item.path();
        if path.is_dir() {
            found.extend(unlisted(base, &path, names)?);
        } else if path.extension().is_some_and(|e| e == "css") {
            let rel = path
                .strip_prefix(base)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if !names.contains(&rel) {
                found.push(rel);
            }
        }
    }
    found.sort();
    Ok(found)
}
