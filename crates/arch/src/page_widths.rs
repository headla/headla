//! Page kinds (issue #495): the width of a page comes from its kind (a list page uses the whole width, a form page a readable column),
//! written by the shared page frame and set in `admin/styles/layout/form-page.css`. A page in `admin/src/features` never sets a width, a
//! minimum width or a maximum width of its own in a `style:` attribute; one that needs a size for a part of its form uses a class of the
//! stylesheet.

pub use crate::comments::without_rust_comments;

/// The CSS widths (`width`, `min-width`, `max-width`) a `style:` attribute on this line sets, as written (`max-width:320px`).
fn widths_on(line: &str) -> Vec<String> {
    let Some(at) = line.find("style:") else {
        return vec![];
    };
    let css = &line[at..];
    let bytes = css.as_bytes();
    let mut found = vec![];
    for (i, _) in css.match_indices("width") {
        let before = if i == 0 { b' ' } else { bytes[i - 1] };
        let start = if css[..i].ends_with("max-") || css[..i].ends_with("min-") {
            i - 4
        } else {
            i
        };
        let starts_property = start == i && !(before.is_ascii_alphanumeric() || before == b'-')
            || start != i
                && !(start > 0
                    && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'-'));
        let rest = css[i + 5..].trim_start();
        if starts_property && rest.starts_with(':') {
            let end = css[i..].find([';', '"']).map_or(css.len(), |e| i + e);
            found.push(css[start..end].split_whitespace().collect::<String>());
        }
    }
    found
}

/// The pages of the features that set a width of their own: (path, line number, what they set). The tests of a feature are left out.
pub fn widths_set_by_pages(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/src/features/")
            || path.ends_with("_tests.rs")
            || path.contains("/tests/")
        {
            continue;
        }
        for (n, line) in without_rust_comments(text).lines().enumerate() {
            for width in widths_on(line) {
                found.push(format!("{path}:{}: sets `{width}` itself", n + 1));
            }
        }
    }
    found
}

/// The rules of the feature stylesheets that give a whole page (a selector naming a `-layout`, a `-page` or a `system-card`) a maximum
/// width of its own: (path, line number, the selector). The width of a page comes from its kind; a size for a part of a form is a class
/// of `layout/form-page.css`.
pub fn page_widths_in_styles(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/styles/features/") {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            let Some((selector, body)) = line.split_once('{') else {
                continue;
            };
            let names_a_page = ["-layout", "-page", "system-card"]
                .iter()
                .any(|w| selector.contains(w));
            let sets_max = body.split(';').any(|d| {
                d.trim_start()
                    .trim_start_matches('{')
                    .trim()
                    .starts_with("max-width:")
            });
            if names_a_page && sets_max {
                found.push(format!(
                    "{path}:{}: `{}` sets a max-width itself",
                    n + 1,
                    selector.trim()
                ));
            }
        }
    }
    found
}

/// Keys of the columns that show a date.
fn is_date_key(key: &str) -> bool {
    key.ends_with("_at")
        || [
            "timestamp",
            "when",
            "created",
            "expires",
            "last_used",
            "last_access",
            "updated",
            "modified",
            "uploaded",
        ]
        .contains(&key)
}

/// The date columns of the features whose minimum width is a number or a constant, not `date_width(..)` (issue #981: a date's width follows the
/// language): (path, line number, the column). The tests of a feature are left out.
pub fn date_columns_with_fixed_width(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/src/features/") || path.ends_with("_tests.rs") {
            continue;
        }
        let code = without_rust_comments(text);
        for (at, _) in code.match_indices("Column::new(\"") {
            let key = code[at + 13..].split('"').next().unwrap_or_default();
            let end = code[at + 13..]
                .find("Column::new(")
                .map_or(code.len(), |e| at + 13 + e);
            let chain = &code[at..end];
            let fixed = chain
                .match_indices(".min(")
                .any(|(i, _)| !chain[i + 5..].trim_start().starts_with("date_width("));
            if is_date_key(key) && fixed {
                let line = code[..at].matches('\n').count() + 1;
                found.push(format!(
                    "{path}:{line}: the date column `{key}` has a fixed minimum width"
                ));
            }
        }
    }
    found.extend(date_kinds_with_fixed_width(sources));
    found
}

/// The arms of a `sizing()` match (a table sized by the kind of its fields) that name a date kind and give it a number, not `date_width(..)`.
fn date_kinds_with_fixed_width(sources: &[(String, String)]) -> Vec<String> {
    const KINDS: [&str; 4] = ["\"date\"", "\"dateTime\"", "\"time\"", "\"timestamp\""];
    let mut found = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/src/features/") || path.ends_with("_tests.rs") {
            continue;
        }
        let code = without_rust_comments(text);
        let Some(start) = code.find("fn sizing(") else {
            continue;
        };
        let line0 = code[..start].matches('\n').count();
        let body = code[start..].split("\n}").next().unwrap_or_default();
        for (n, line) in body.lines().enumerate() {
            let Some((pattern, value)) = line.split_once("=>") else {
                continue;
            };
            if KINDS.iter().any(|k| pattern.contains(k)) && !value.contains("date_width(") {
                found.push(format!(
                    "{path}:{}: the date kind in {} has a fixed width",
                    line0 + n + 1,
                    pattern.trim()
                ));
            }
        }
    }
    found
}
