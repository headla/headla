//! The small rule builder (issue #95): the condition of a rule is picked as a field, an operator and a value, and written as the
//! expression the server reads (`status == 'published'`). A condition that does not have that shape (`a > 1 && b < 2`) is shown in the
//! advanced mode, where the expression is written as text; the two modes edit the same text.

use crate::components::{Opt, SegmentedControl, SelectField, TextField};
use crate::i18n::t;
use dioxus::prelude::*;

/// The operators of the builder: (id, the symbol of the expression). `empty` and `filled` compare with nothing and take no value.
const OPS: [(&str, &str); 8] = [
    ("eq", "=="),
    ("ne", "!="),
    ("gt", ">"),
    ("ge", ">="),
    ("lt", "<"),
    ("le", "<="),
    ("empty", "== null"),
    ("filled", "!= null"),
];

/// A condition as the builder shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    pub field: String,
    pub op: &'static str,
    pub value: String,
}

fn symbol(op: &str) -> &'static str {
    OPS.iter()
        .find(|(id, _)| *id == op)
        .map_or("==", |(_, s)| s)
}

/// Does the operator compare with a value (not with nothing)?
pub fn takes_value(op: &str) -> bool {
    !matches!(op, "empty" | "filled")
}

/// The value as the expression writes it: for a field that holds text (`text`) always in quotes, else a number and yes or no as
/// they are and any other text in quotes.
fn literal(v: &str, text: bool) -> String {
    let t = v.trim();
    if !text && (t.parse::<f64>().is_ok() || t == "true" || t == "false") {
        return t.to_string();
    }
    format!("'{}'", t.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// The value as the person typed it, from the text of the expression; None when it is not a number, yes or no, or a quoted text.
fn unliteral(v: &str) -> Option<String> {
    let v = v.trim();
    if v.parse::<f64>().is_ok() || v == "true" || v == "false" {
        return Some(v.to_string());
    }
    let inner = v
        .strip_prefix('\'')
        .and_then(|r| r.strip_suffix('\''))
        .or_else(|| v.strip_prefix('"').and_then(|r| r.strip_suffix('"')))?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some(next)) => {
                out.push(next);
                chars.next();
            }
            ('\'' | '"', _) => return None,
            _ => out.push(c),
        }
    }
    Some(out)
}

/// The expression of a condition on a field that holds text (`text`) or not.
pub fn write(p: &Parts, text: bool) -> String {
    let sym = symbol(p.op);
    if takes_value(p.op) {
        format!("{} {sym} {}", p.field, literal(&p.value, text))
    } else {
        format!("{} {sym}", p.field)
    }
}

/// The condition an expression says, when it has the shape of the builder: a field of `keys`, an operator and a value.
pub fn read(src: &str, keys: &[String]) -> Option<Parts> {
    let src = src.trim();
    let field = keys
        .iter()
        .filter(|k| {
            src.strip_prefix(k.as_str())
                .is_some_and(|r| r.starts_with(' '))
        })
        .max_by_key(|k| k.len())?;
    let rest = src[field.len()..].trim();
    let mk = |op, value: String| Parts {
        field: field.clone(),
        op,
        value,
    };
    for (id, sym) in OPS.iter().filter(|(id, _)| !takes_value(id)) {
        if rest == *sym {
            return Some(mk(id, String::new()));
        }
    }
    let mut by_length: Vec<&(&str, &str)> = OPS.iter().filter(|(id, _)| takes_value(id)).collect();
    by_length.sort_by_key(|(_, s)| std::cmp::Reverse(s.len()));
    let (id, sym) = by_length.into_iter().find(|(_, s)| rest.starts_with(s))?;
    Some(mk(id, unliteral(&rest[sym.len()..])?))
}

/// The expression after one part of the condition changed.
fn next(from: &Parts, texts: &[String], change: impl FnOnce(&mut Parts)) -> String {
    let mut p = from.clone();
    change(&mut p);
    write(&p, texts.contains(&p.field))
}

fn op_label(id: &str) -> String {
    match id {
        "ne" => t!("model-model-op-ne"),
        "gt" => t!("model-model-op-gt"),
        "ge" => t!("model-model-op-ge"),
        "lt" => t!("model-model-op-lt"),
        "le" => t!("model-model-op-le"),
        "empty" => t!("model-model-op-empty"),
        "filled" => t!("model-model-op-filled"),
        _ => t!("model-model-op-eq"),
    }
    .to_string()
}

/// The simple mode of a condition: the field, how it is compared and the value it is compared with.
#[component]
fn SimpleCondition(
    shown: Parts,
    fields: Vec<(String, String)>,
    texts: Vec<String>,
    testid: String,
    onchange: EventHandler<String>,
) -> Element {
    let ops: Vec<(String, String)> = OPS
        .iter()
        .map(|(id, _)| (id.to_string(), op_label(id)))
        .collect();
    let (on_field, on_op, on_value) = (shown.clone(), shown.clone(), shown.clone());
    let (t_field, t_op, t_value) = (texts.clone(), texts.clone(), texts);
    rsx! {
        div { class: "grid-2",
            SelectField { label: t!("model-model-rule-field"), testid: "{testid}-field", value: shown.field.clone(), options: fields,
                onchange: move |v: String| onchange.call(next(&on_field, &t_field, |p| p.field = v)) }
            SelectField { label: t!("model-model-rule-operator"), testid: "{testid}-op", value: shown.op.to_string(), options: ops,
                onchange: move |v: String| onchange.call(next(&on_op, &t_op, |p| p.op = OPS.iter().find(|(id, _)| *id == v).map_or("eq", |(id, _)| id))) }
        }
        if takes_value(shown.op) {
            TextField { label: t!("model-model-rule-compare"), testid: "{testid}-value", value: shown.value.clone(), placeholder: t!("model-model-rule-compare-placeholder"),
                oninput: move |v: String| onchange.call(next(&on_value, &t_value, |p| p.value = v)) }
        }
    }
}

/// The condition of a rule: the builder, or the expression as text. `fields` are the (key, label) of the fields it may read.
#[component]
pub fn ConditionBuilder(
    value: String,
    fields: Vec<(String, String)>,
    /// The keys of the fields that hold text: a value compared with one is always written in quotes.
    texts: Vec<String>,
    testid: String,
    onchange: EventHandler<String>,
) -> Element {
    let keys: Vec<String> = fields.iter().map(|(k, _)| k.clone()).collect();
    let parts = read(&value, &keys);
    let mut advanced = use_signal(|| !value.trim().is_empty() && parts.is_none());
    let shown = parts.unwrap_or_else(|| Parts {
        field: keys.first().cloned().unwrap_or_default(),
        op: "eq",
        value: String::new(),
    });
    let modes = vec![
        Opt::new("simple", t!("model-model-rule-mode-simple")),
        Opt::new("advanced", t!("model-model-rule-mode-advanced")),
    ];
    let mode = if advanced() { "advanced" } else { "simple" }.to_string();
    rsx! {
        div { class: "stack", "data-testid": "{testid}",
            SegmentedControl { label: t!("model-model-rule-when"), options: modes, testid: "{testid}-mode",
                value: mode,
                onchange: move |v: String| advanced.set(v == "advanced") }
            if advanced() {
                TextField { label: t!("model-model-rule-when"), testid: "{testid}-text", value: value.clone(), placeholder: t!("model-model-rule-when-example"),
                    oninput: move |v: String| onchange.call(v) }
            } else {
                SimpleCondition { shown, fields, texts, testid: testid.clone(), onchange }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Vec<String> {
        ["status", "status_note", "total"]
            .map(String::from)
            .to_vec()
    }

    // No admin test covers this builder; the closest, `field_rules` of the same folder, has none either, so these stand alone.
    #[test]
    fn a_condition_is_written_and_read_back() {
        for (field, op, value, text) in [
            ("status", "eq", "published", "status == 'published'"),
            ("total", "gt", "100", "total > 100"),
            ("total", "le", "9.5", "total <= 9.5"),
            ("status", "ne", "it's", "status != 'it\\'s'"),
            ("status", "empty", "", "status == null"),
            ("status", "filled", "", "status != null"),
            ("status", "eq", "true", "status == true"),
        ] {
            let p = Parts {
                field: field.into(),
                op: OPS
                    .iter()
                    .find(|(id, _)| *id == op)
                    .map_or("eq", |(id, _)| id),
                value: value.into(),
            };
            assert_eq!(write(&p, false), text);
            assert_eq!(read(text, &keys()), Some(p), "{text}");
        }
    }

    #[test]
    fn a_value_compared_with_a_text_field_is_always_quoted() {
        // The closest test is the one above; it writes for fields of any kind, and only this one knows the field holds text.
        let zip = |value: &str| Parts {
            field: "zip".into(),
            op: "eq",
            value: value.into(),
        };
        assert_eq!(write(&zip("100"), true), "zip == '100'");
        assert_eq!(write(&zip("true"), true), "zip == 'true'");
        assert_eq!(write(&zip("100"), false), "zip == 100");
        assert_eq!(read("zip == '100'", &["zip".into()]), Some(zip("100")));
    }

    #[test]
    fn a_condition_with_another_shape_is_left_to_the_advanced_mode() {
        for text in [
            "total > 1 && total < 5",
            "nope == 1",
            "status == total",
            "size(status) > 1",
            "status == 'a' + 'b'",
        ] {
            assert_eq!(read(text, &keys()), None, "{text}");
        }
        assert_eq!(
            read("status_note == 'x'", &keys()).map(|p| p.field),
            Some("status_note".into())
        );
    }
}
