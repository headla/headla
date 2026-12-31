//! Icon-only buttons (issue #511): a button that shows only an icon (class `icon-btn`) must say what it does. It has an `aria-label`
//! (a menu button a `label:`) so a screen reader hears a name, and no `title:` of its own: the one tooltip layer of the admin
//! (`components/overlays/icon_tips.rs`) shows that label on hover and on keyboard focus, and a native title would add a second tooltip.

#[cfg(test)]
mod components_tests;
pub(crate) mod scan;

use crate::comments::without_rust_comments;
use crate::icon_calls::{draws_icon, starts_icon, with_one_icon_call};
use scan::{after_matching, char_literal_end, is_element, skip_string, step_over, word_before};

/// An element being read: its name, where its text starts and the line it starts on.
struct Open {
    name: String,
    element: bool,
    start: usize,
    line: usize,
}

/// Every element (a name followed by `{ … }`) for which `keep(name, text)` is true: (element name, text, line), in line order.
fn elements(text: &str, keep: impl Fn(&str, &str) -> bool) -> Vec<(String, String, usize)> {
    let b = text.as_bytes();
    let (mut stack, mut found, mut line, mut i) = (Vec::<Open>::new(), vec![], 1, 0);
    while i < b.len() {
        match b[i] {
            b'\n' => line += 1,
            b'\'' => {
                if let Some(end) = char_literal_end(text, i) {
                    i = end;
                    continue;
                }
            }
            b'"' => {
                let end = skip_string(b, i);
                line += text[i..end].matches('\n').count();
                i = end;
                continue;
            }
            b'{' => stack.push(Open {
                name: word_before(text, i),
                element: is_element(text, i),
                start: i,
                line,
            }),
            b'}' => {
                if let Some(open) = stack.pop() {
                    let body = &text[open.start..=i];
                    if open.element && keep(&open.name, body) {
                        found.push((open.name, body.to_string(), open.line));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    found.sort_by_key(|f| f.2);
    found
}

/// Does a class string mark an icon-only button: `icon-btn` (the sized square) or `icon-tip` (a button with a look of its own).
fn marks_icon(class: &str) -> bool {
    class.contains("icon-btn") || class.contains("icon-tip")
}

/// Is the brace at `at` the start of a child (after a comma, a child or nothing), not the block of a closure (`move |_| {`) or of a `match`?
fn at_child_position(text: &str, at: usize) -> bool {
    text[..at]
        .trim_end()
        .chars()
        .next_back()
        .is_none_or(|c| ",}{".contains(c))
}

/// Does a child other than an icon start at `i`: a word that opens an element (`span {`, `t!(`), or an `if` or `match` whose first block
/// draws no icon (one that draws an icon is judged by that icon)?
fn starts_other_child(inner: &str, i: usize) -> bool {
    let rest = &inner[i..];
    let word = rest
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .unwrap_or("");
    let prev = inner.as_bytes().get(i.wrapping_sub(1)).copied();
    let starts_word = prev.is_none_or(|p| !p.is_ascii_alphanumeric() && p != b'_');
    if !starts_word || word.is_empty() || rest.starts_with("icons::") {
        return false;
    }
    if word == "if" || word == "match" {
        let open = rest.find('{').map_or(inner.len(), |at| i + at);
        return !draws_icon(&inner[i..after_matching(inner, open).min(inner.len())]);
    }
    let opens = rest[word.len()..].trim_start();
    let brace = i + rest.len() - opens.len();
    opens.starts_with("!(") || (opens.starts_with('{') && is_element(inner, brace))
}

/// What the code at `i` adds to an element's own level: (icons, other children). `kinds` holds the open braces (true for an element),
/// so an icon inside an `if` or `match` arm (no element between) still belongs to the element; `depth` is 0 at the element's own level.
fn own_level(inner: &str, i: usize, depth: usize, kinds: &[bool]) -> (usize, usize) {
    let rest = &inner[i..];
    let after_colon = inner[..i].trim_end().ends_with(':');
    let in_arm = !kinds.contains(&true);
    if in_arm && starts_icon(inner, i) {
        return (1, 0);
    }
    if depth != 0 {
        return (0, 0);
    }
    if rest.starts_with('{') && !is_element(inner, i) && at_child_position(inner, i) {
        // An expression child: `{icons::icon(..)}` is an icon, any other expression may be a text.
        return (0, usize::from(!starts_icon(rest[1..].trim_start(), 0)));
    }
    (0, usize::from(!after_colon && starts_other_child(inner, i)))
}

/// What an element holds at its own level (inside its braces, not inside a child): the icons it draws and the other children (a text,
/// a `t!` call, an element that is not an icon, an expression), and whether a string of its own attributes marks an icon button. A string
/// or call after `:` is an attribute value, one before `:` a key.
fn children(body: &str) -> (usize, usize, bool) {
    let inner = &body[1..body.len() - 1];
    let b = inner.as_bytes();
    let (mut icons, mut others, mut depth, mut i, mut classed) = (0, 0, 0usize, 0, false);
    let mut kinds = Vec::<bool>::new();
    while i < b.len() {
        if let Some(next) = step_over(inner, i) {
            i = next;
            continue;
        }
        if b[i] == b'"' {
            let end = skip_string(b, i);
            let key = inner[end..].trim_start().starts_with(':');
            classed |= !kinds.contains(&true) && marks_icon(&inner[i..end]);
            let value = inner[..i].trim_end().ends_with(':');
            others += usize::from(depth == 0 && !key && !value);
            i = end;
            continue;
        }
        let (add_icons, add_others) = own_level(inner, i, depth, &kinds);
        (icons, others) = (icons + add_icons, others + add_others);
        match b[i] {
            b'{' => {
                kinds.push(is_element(inner, i));
                depth += 1;
            }
            b'}' => {
                kinds.pop();
                depth = depth.saturating_sub(1);
            }
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    (icons, others, classed)
}

/// Does the element show only an icon: it is a button, a link or a menu button that draws an icon and has no other child?
fn shows_only_an_icon(name: &str, body: &str) -> bool {
    let (icons, others, _) = children(body);
    ["button", "a", "PopoverButton"].contains(&name) && icons > 0 && others == 0
}

/// Does the element name `icon-btn` in a string of its own attributes (not of a child)?
fn has_class(body: &str) -> bool {
    children(body).2
}

/// The text of an element without its child elements (their braces and what is in them): what the element itself says.
fn own_text(body: &str) -> String {
    let b = body.as_bytes();
    let (mut out, mut open, mut i) = (String::new(), Vec::<bool>::new(), 0);
    while i < b.len() {
        if b[i] == b'"' {
            let end = skip_string(b, i);
            if !open.contains(&true) {
                out.push_str(&body[i..end]);
            }
            i = end;
            continue;
        }
        match b[i] {
            b'{' if i > 0 => open.push(is_element(body, i)),
            b'}' if i + 1 < b.len() => {
                open.pop();
            }
            _ => {}
        }
        if !open.contains(&true) {
            out.push(body[i..].chars().next().unwrap_or(' '));
        }
        i += body[i..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

/// The components that draw their `label:` as the name of the button (its `aria-label`). On any other element a `label:` names nothing.
const NAMED_BY_LABEL: [&str; 1] = ["PopoverButton"];

/// What is wrong with an icon button, if anything.
fn fault(name: &str, body: &str) -> Option<&'static str> {
    if shows_only_an_icon(name, body) && !has_class(body) {
        return Some(
            "an icon-only button or link has the class icon-btn, so the tooltip layer serves it",
        );
    }
    let own = own_text(body);
    let has = |property| scan::has_property(&own, property);
    let named = has("\"aria-label\"") || (NAMED_BY_LABEL.contains(&name) && has("label"));
    if !named {
        Some("an icon-only button needs an aria-label (a menu button a label:)")
    } else if has("title") || has("\"title\"") {
        Some("an icon-only button has no title: the tooltip layer shows its aria-label")
    } else {
        None
    }
}

/// The icon-only buttons of the admin (test files left out) that have no label, or a native `title:`: `path:line: what is wrong`.
pub fn icon_buttons_without_a_label(sources: &[(String, String)]) -> Vec<String> {
    let mut out = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/src/") || path.contains("_tests") || path.contains("/tests/") {
            continue;
        }
        let code = with_one_icon_call(path, &without_rust_comments(text));
        for (name, body, line) in elements(&code, |n, b| has_class(b) || shows_only_an_icon(n, b)) {
            if let Some(why) = fault(&name, &body) {
                out.push(format!("{path}:{line}: {why}"));
            }
        }
    }
    out
}
