//! Adding a field by what it is (issue #259): the dialog asks "What is it?" first, so a Tags, Colour, Slider and Date field are made by
//! picking the kind (no data type chosen by hand) and each is stored as its control needs; the key follows the label; the list says the
//! kind; and putting the fields in another order does not change what names the items of the collection.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("field-kinds", 385, |c, r| {
    if let Some(admin) = c.admin {
        field_kinds(admin, c.target, r).await;
    }
});

const COLLECTION: &str = "kind_things";

/// On the open collection: add a field by picking its kind (Text is the one a new field starts on), typing its label, and saving. The key must
/// follow the label.
async fn add(a: &Admin, label: &str, kind: &str, key: &str) -> Result<(), String> {
    a.click("[data-testid=new-field]").await?;
    a.wait("[data-testid=field-kind]").await?;
    // The kind comes first, then the label, then the key and the stored type.
    let order: bool = a
        .eval("(() => { const q = s => document.querySelector(`[data-testid=${s}]`); return !!(q('field-kind').compareDocumentPosition(q('field-label')) & 4) && !!(q('field-label').compareDocumentPosition(q('field-name')) & 4); })()")
        .await?;
    if !order {
        return Err("the dialog does not ask for the kind, then the label, then the key".into());
    }
    a.choose("[data-testid=field-kind]", kind).await?;
    a.type_into("[data-testid=field-label]", label).await?;
    let typed: String = a
        .eval("document.querySelector('[data-testid=field-name] input, input[data-testid=field-name]').value")
        .await?;
    if typed != key {
        return Err(format!("the label {label:?} gave the key {typed:?}, not {key:?}"));
    }
    a.click("[data-testid=field-save]").await?;
    a.wait_toast("Field saved").await?;
    a.wait_until(
        "the field in the list",
        &format!("[...document.querySelectorAll('[data-testid=field-row]')].some(r => r.dataset.id === {key:?})"),
    )
    .await
}

/// A field as the API says it: its stored type and its control.
async fn stored(t: &Target, token: &str, field: &str) -> (String, String) {
    let f = t.data(token, "GET", &format!("/fields/{COLLECTION}/{field}"), Value::Null).await;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    (text(&f["type"]), text(&f["meta"]["control"]))
}

async fn kinds(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto(&format!("/admin/model/{COLLECTION}")).await?;
    a.wait("[data-testid=fields-table]").await?;
    add(a, "Title", "c:text", "title").await?;
    add(a, "Tag list", "c:tags", "tag_list").await?;
    add(a, "Shade", "c:color", "shade").await?;
    add(a, "Level", "c:slider", "level").await?;
    add(a, "Opens on", "c:date", "opens_on").await?;
    let wanted = [
        ("tag_list", "json", "tags"),
        ("shade", "string", "color"),
        ("level", "integer", "slider"),
        ("opens_on", "dateTime", "date"),
    ];
    for (field, field_type, control) in wanted {
        let (got_type, got_control) = stored(t, token, field).await;
        if got_type != field_type || got_control != control {
            return Err(format!("{field} is stored as {got_type} with the control {got_control}, not {field_type} with {control}"));
        }
    }
    // The list says what each is, not how it is stored.
    let rows: String = a
        .eval("[...document.querySelectorAll('[data-testid=field-row]')].map(r => r.innerText.replace(/\\s+/g, ' ')).join(' | ')")
        .await?;
    if rows.contains("JSON") {
        return Err(format!("the list names a storage type, not the kind: {rows}"));
    }
    // No key in code font and no arrow in the list (issue #341): the key is in the quick look.
    let code = a.count("[data-testid=field-row] .mono").await;
    if code != 0 || rows.contains("opens_on") || rows.contains('→') {
        return Err(format!("the list shows {code} keys in code font or an arrow: {rows}"));
    }
    Ok("a Tags, Colour, Slider and Date field were made by picking the kind, each stored as its control needs, with the key following the label".into())
}

/// The first short text names the items; putting it last (and back) does not change that.
async fn label_field(t: &Target, token: &str) -> Result<String, String> {
    let named = |c: Value| c["meta"]["title_field"].as_str().unwrap_or_default().to_string();
    let path = format!("/collections/{COLLECTION}");
    let before = named(t.data(token, "GET", &path, Value::Null).await);
    if before != "title" {
        return Err(format!("the first short text did not name the items: {before:?}"));
    }
    let last = json!({"fields": ["id", "note", "tag_list", "shade", "level", "opens_on", "title"]});
    t.data(token, "PUT", &format!("/fields/{COLLECTION}"), last).await;
    let moved = named(t.data(token, "GET", &path, Value::Null).await);
    if moved != "title" {
        return Err(format!("after the fields were reordered the items are named by {moved:?}"));
    }
    Ok("the first short text names the items and reordering the fields does not change it".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let fields = json!([{"field": "note", "type": "text"}]);
    t.data(&token, "POST", "/collections", json!({"collection": COLLECTION, "fields": fields})).await;
    let result = async {
        let made = kinds(a, t, &token).await.map_err(|e| format!("the kind picker: {e}"))?;
        let label = label_field(t, &token).await.map_err(|e| format!("the label field: {e}"))?;
        Ok(format!("{made}; {label}"))
    }
    .await;
    t.data(&token, "DELETE", &format!("/collections/{COLLECTION}"), Value::Null).await;
    result
}

pub(crate) async fn field_kinds(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("field-kinds", true, d),
        Err(e) => {
            let said = a
                .eval::<String>("(document.querySelector('[role=dialog]') || document.body).innerText.replace(/\\s+/g, ' ').slice(0, 600)")
                .await
                .unwrap_or_default();
            r.record(
                "field-kinds",
                false,
                format!("{e} (at {}; the page says: {said}; the console: {:?})", a.path().await, a.console_errors()),
            )
        }
    }
}
