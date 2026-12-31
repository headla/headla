//! The collection the control check works on (issue #270): `control_checks`, with a `name` and one field for each control of the
//! registry (the key is the id of the control with `_` for `-`), made as the control's script says: a field of a type (with choices
//! when the control picks from them), a relation to a collection of two rows named `one` and `two`, or a relation to the media
//! library with two pictures. Everything is taken away again at the end; of the media library only the pictures this run put in.

use super::page::id_of;
use crate::target::{Request, Target};
use headla::libs::core::files::multipart;
use headla::libs::core::presentation::controls;
use headla::libs::core::presentation::script::{Setup, CHOICES};
use serde_json::{json, Value};

/// The collection of the check.
pub const COLLECTION: &str = "control_checks";

/// The key of the field of a control.
pub fn key(control: &str) -> String {
    control.replace('-', "_")
}

/// The collection a related field points at.
fn related(key: &str) -> String {
    format!("cc_{key}")
}

async fn call(t: &Target, token: &str, method: &'static str, path: &str, body: Value) -> Result<Value, String> {
    let r = t.call(Request::new(method, path).token(Some(token)).body(body)).await;
    if r.status >= 300 {
        return Err(format!("{method} {path} answered {}: {}", r.status, r.text));
    }
    Ok(r.data().clone())
}

/// A field of a type, with its control and options.
fn plain(control: &str, t: headla::libs::core::model::FieldType, options: Value) -> Value {
    let needs = controls::shared().get(control).is_some_and(|c| c.needs_choices());
    let mut meta = json!({"control": control, "control_options": options});
    if needs {
        meta["options"] = json!({"choices": CHOICES});
    }
    json!({"field": key(control), "type": t.api_name(), "meta": meta})
}

/// The relation of a field, made after the collection, with the rows to pick from.
async fn relate(t: &Target, token: &str, control: &str, kind: &str) -> Result<(), String> {
    let k = key(control);
    let other = related(&k);
    call(t, token, "POST", "/collections", json!({"collection": other, "fields": [{"field": "name", "type": "string"}]})).await?;
    for name in ["one", "two"] {
        call(t, token, "POST", &format!("/items/{other}"), json!({"name": name})).await?;
    }
    let body = match kind {
        "o2m" => json!({"kind": kind, "collection": COLLECTION, "related": other, "field": "owner", "alias": k}),
        "m2m" => json!({"kind": kind, "collection": COLLECTION, "related": other, "alias": k}),
        _ => json!({"kind": kind, "collection": COLLECTION, "related": other, "field": k}),
    };
    call(t, token, "POST", "/relations", body).await?;
    Ok(())
}

/// Two pictures in the media library, `one.png` and `two.png`; their ids go to `files` one by one, so an upload that fails leaves the
/// others known.
async fn pictures(t: &Target, token: &str, files: &mut Vec<String>) -> Result<(), String> {
    for name in ["one.png", "two.png"] {
        let (kind, body) = multipart(name, &headla_testkit::pictures::striped());
        let r = t.call(Request::new("POST", "/files").token(Some(token)).raw(kind, body)).await;
        if r.status >= 300 {
            return Err(format!("the upload of {name} answered {}: {}", r.status, r.text));
        }
        files.push(id_of(&r.data()["id"]).ok_or_else(|| format!("the upload of {name} gave no id: {}", r.text))?);
    }
    Ok(())
}

/// Make the collection and every field; the ids of the pictures put in the media library go to `files`.
pub async fn make(t: &Target, token: &str, files: &mut Vec<String>) -> Result<(), String> {
    remove(t, token, &[]).await;
    let mut fields = vec![json!({"field": "name", "type": "string"})];
    let mut later = vec![];
    for c in controls::rules_shared().all() {
        let s = c.script();
        let options: Value = serde_json::from_str(s.options).map_err(|e| format!("{}: options {e}", c.id()))?;
        match s.setup {
            Setup::Field(ft) | Setup::Person(ft) => fields.push(plain(c.id(), ft, options)),
            other => later.push((c.id(), other, options)),
        }
    }
    call(t, token, "POST", "/collections", json!({"collection": COLLECTION, "fields": fields})).await?;
    let mut library = false;
    for (control, setup, options) in later {
        match setup {
            Setup::Related(kind) => relate(t, token, control, kind).await?,
            _ => {
                let body = json!({"kind": "m2o", "collection": COLLECTION, "related": "files", "field": key(control)});
                call(t, token, "POST", "/relations", body).await?;
                library = true;
            }
        }
        let meta = json!({"meta": {"control": control, "control_options": options}});
        call(t, token, "PATCH", &format!("/fields/{COLLECTION}/{}", key(control)), meta).await?;
    }
    if library {
        pictures(t, token, files).await?;
    }
    Ok(())
}

/// Take the collections away (what is not there is no error) and the pictures of these ids: never a file by its name, which could be a
/// person's own.
pub async fn remove(t: &Target, token: &str, files: &[String]) {
    let gone = |path: String| async move {
        t.call(Request::new("DELETE", &path).token(Some(token))).await;
    };
    gone(format!("/collections/{COLLECTION}")).await;
    for c in controls::rules_shared().all() {
        let other = related(&key(c.id()));
        gone(format!("/collections/{COLLECTION}_{other}")).await;
        gone(format!("/collections/{other}")).await;
    }
    for id in files {
        gone(format!("/files/{id}")).await;
    }
}
