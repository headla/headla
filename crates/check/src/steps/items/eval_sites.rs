//! What each `eval` call of a step's source reads (issue #855), for the source tests that keep a look read off a single `eval`:
//! the call's whole argument, over as many lines as rustfmt gives it, and, when that argument is a local variable, the value the
//! variable was given. A test only helper; the self-test itself never reads its own source.
#![cfg(test)]

/// The argument of every `.eval(` and `.eval::<…>(` call in `code`, in order; a bare variable (`&js`, `js`) is followed by its
/// `let` value.
pub(super) fn eval_args(code: &str) -> Vec<String> {
    let mut out = vec![];
    for (at, _) in code.match_indices(".eval") {
        let rest = &code[at + ".eval".len()..];
        let rest = rest.strip_prefix("::").map_or(Some(rest), |r| r.find('(').map(|i| &r[i..]));
        let Some(arg) = rest.and_then(|r| r.strip_prefix('(')).map(|r| &r[..closing(r)]) else {
            continue;
        };
        let mut read = arg.to_string();
        if let Some(name) = variable(arg) {
            read.push_str(let_value(&code[..at], name));
        }
        out.push(read);
    }
    out
}

/// Where the parenthesis that closes an argument list opened just before `text` is: nested parentheses and string literals are
/// skipped; the end of `text` when it never closes.
fn closing(text: &str) -> usize {
    first_outside(text, ')')
}

/// Where the first `end` outside string literals and nested parentheses is in `text`; the end of `text` when there is none.
fn first_outside(text: &str, end: char) -> usize {
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for (i, c) in text.char_indices() {
        match (quoted, escaped, c) {
            (true, true, _) => escaped = false,
            (true, false, '\\') => escaped = true,
            (_, false, '"') => quoted = !quoted,
            (false, _, c) if c == end && depth == 0 => return i,
            (false, _, '(') => depth += 1,
            (false, _, ')') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    text.len()
}

/// The local variable an argument reads: a bare name (`js`, `&js`) or the name a method call starts from (`js.as_str()`);
/// `None` for a literal, a macro or a function call.
fn variable(arg: &str) -> Option<&str> {
    let arg = arg.trim().trim_start_matches('&');
    let end = arg.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(arg.len());
    let (name, rest) = arg.split_at(end);
    (!name.is_empty() && (rest.is_empty() || rest.starts_with('.'))).then_some(name)
}

/// The value of the last `let name =` (or `let name: T =`, either with `mut`) in `before`, up to its own `;` (not one inside a
/// string); empty when there is none.
fn let_value<'a>(before: &'a str, name: &str) -> &'a str {
    let starts = [format!("let {name} ="), format!("let {name}:"), format!("let mut {name} ="), format!("let mut {name}:")];
    let Some(at) = starts.iter().filter_map(|s| before.rfind(s.as_str())).max() else {
        return "";
    };
    let value = &before[at..];
    &value[..first_outside(value, ';')]
}

#[cfg(test)]
mod tests {
    use super::eval_args;

    // Closest existing test: `table_resize::tests::table_resize_reads_its_faults_steadily`; it checks the real step file, which has
    // none of the wrapped or variable calls these cases need, so the scanner is tested here on its own text.
    #[test]
    fn every_eval_call_site_is_read_whole() {
        let wrapped = "let x = a\n    .eval::<String>(\n        MENU_FAULTS,\n    )\n    .await?;";
        assert_eq!(eval_args(wrapped), vec!["\n        MENU_FAULTS,\n    ".to_string()]);
        let named = "let js = format!(\"a; [{MENU_FAULTS}]\");\nlet f: String = a.eval(&js).await?;";
        let got = eval_args(named);
        assert_eq!(got.len(), 1);
        assert!(got[0].starts_with("&js") && got[0].contains("MENU_FAULTS"), "{got:?}");
        let nested = "a.eval(&format!(\"({}) < {w}\", width_of(\"t\"))).await?; a.read_steady(MENU_FAULTS, L)";
        assert_eq!(eval_args(nested), vec!["&format!(\"({}) < {w}\", width_of(\"t\"))".to_string()]);
        let quoted = "a.eval(\"f(')')\").await?;";
        assert_eq!(eval_args(quoted), vec!["\"f(')')\"".to_string()]);
        let mutable = "let mut js = format!(\"[{MENU_FAULTS}]\");\njs.push(';');\nlet f: String = a.eval(&js).await?;";
        let got = eval_args(mutable);
        assert!(got[0].starts_with("&js") && got[0].contains("MENU_FAULTS"), "{got:?}");
        let method = "let js: String = format!(\"[{MENU_FAULTS}]\");\nlet f: String = a.eval(js.as_str()).await?;";
        let got = eval_args(method);
        assert!(got[0].starts_with("js.as_str()") && got[0].contains("MENU_FAULTS"), "{got:?}");
        let call = "let js = 1;\na.eval(format!(\"{js}\")).await?;";
        assert_eq!(eval_args(call), vec!["format!(\"{js}\")".to_string()]);
    }
}
