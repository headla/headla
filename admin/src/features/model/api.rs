//! `/collections`, `/fields` and `/relations`: the data model.

use crate::api::typed::{bare, read, send, send_only};
use crate::app::state::AppState;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_wire::model::{Collection, Field, Index, Relation, Renamed, SqlPreview};
use headla_wire::model_change::{
    CollectionChange, Conversion, FieldOrder, NewCollection, NewIndex, NewRelation, RenameBody,
};
use headla_wire::model_field::{FieldBody, FieldChange};
use headla_wire::model_order::CollectionOrder;

pub async fn collections(st: AppState) -> Result<Vec<Collection>, String> {
    read(st, "/collections").await
}

pub async fn fields(st: AppState) -> Result<Vec<Field>, String> {
    read(st, "/fields").await
}

pub async fn relations(st: AppState) -> Result<Vec<Relation>, String> {
    read(st, "/relations").await
}

pub async fn create_collection(st: AppState, body: &NewCollection) -> Result<(), String> {
    send_only(st, "POST", "/collections", body).await
}

pub async fn update_collection(
    st: AppState,
    coll: &str,
    body: &CollectionChange,
) -> Result<(), String> {
    send_only(st, "PATCH", &format!("/collections/{coll}"), body).await
}

pub async fn delete_collection(st: AppState, coll: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/collections/{coll}")).await
}

/// Make a field of `coll`.
pub async fn create_field(st: AppState, coll: &str, body: &FieldBody) -> Result<(), String> {
    send_only(st, "POST", &format!("/fields/{coll}"), body).await
}

/// Change the field `field` of `coll`: neither its key nor its type nor what it holds (issue #820).
pub async fn change_field(
    st: AppState,
    coll: &str,
    field: &str,
    body: &FieldChange,
) -> Result<(), String> {
    send_only(st, "PATCH", &format!("/fields/{coll}/{field}"), body).await
}

pub async fn delete_field(st: AppState, coll: &str, field: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/fields/{coll}/{field}")).await
}

/// Make a relation of a recipe (`m2o`, `o2m`, `m2m`).
pub async fn create_relation(st: AppState, body: &NewRelation) -> Result<(), String> {
    send_only(st, "POST", "/relations", body).await
}

/// Turn a many-to-one field into a one-to-one (the server checks that no target is linked twice).
pub async fn convert_to_one_to_one(st: AppState, body: &Conversion) -> Result<(), String> {
    send_only(st, "POST", "/relations/convert", body).await
}

/// Make an index on several fields of a collection.
pub async fn create_index(st: AppState, coll: &str, fields: &[String]) -> Result<Index, String> {
    let body = NewIndex {
        fields: fields.to_vec(),
    };
    send(st, "POST", &format!("/indexes/{coll}"), &body).await
}

/// Drop the index of a collection called `name`.
pub async fn drop_index(st: AppState, coll: &str, name: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/indexes/{coll}/{name}")).await
}

/// Put the collections in this order, each in the folder it names (`PUT /collections`): one save for the whole drop (issue #490).
pub async fn order_collections(st: AppState, body: &CollectionOrder) -> Result<(), String> {
    send_only(st, "PUT", "/collections", body).await
}

/// Put the fields of a collection in this order.
pub async fn reorder_fields(st: AppState, coll: &str, order: &[String]) -> Result<(), String> {
    let body = FieldOrder {
        fields: order.to_vec(),
    };
    send_only(st, "PUT", &format!("/fields/{coll}"), &body).await
}

/// The SQL a `POST` to `path` (`/collections`, `/fields/posts`, `/relations`) would run, without running it.
pub async fn preview<B: serde::Serialize>(
    st: AppState,
    path: &str,
    body: &B,
) -> Result<Vec<String>, String> {
    let answer: SqlPreview = send(st, "POST", &format!("{path}?preview=true"), body).await?;
    Ok(answer.sql)
}

/// Ask for the SQL of a `POST` to `path` and put it in `sql`, or why there is none in `error`: the SQL box of the index and collection
/// dialogs.
pub fn show_preview<B: serde::Serialize + 'static>(
    st: AppState,
    path: String,
    body: B,
    (sql, error): (Signal<Vec<String>>, Signal<String>),
) {
    dioxus::core::spawn_forever(async move { show(preview(st, &path, &body).await, (sql, error)) });
}

/// Put the answer of a preview in `sql`, or why there is none in `error` (the other one is emptied); the dialog may be gone by then.
pub fn show(
    answer: Result<Vec<String>, String>,
    (sql, error): (Signal<Vec<String>>, Signal<String>),
) {
    match answer {
        Ok(lines) => {
            set_if_alive(error, String::new());
            set_if_alive(sql, lines);
        }
        Err(e) => {
            set_if_alive(sql, vec![]);
            set_if_alive(error, e);
        }
    }
}

/// Rename the key of a collection (`field` None) or of one of its fields, or, with `preview`, ask what the rename would touch.
/// The answer holds `impact` (lists of what follows) and, once made, `made` (the renamed item).
pub async fn rename(
    st: AppState,
    (coll, field): (&str, Option<&str>),
    (to, alias_days): (&str, u32),
    preview: bool,
) -> Result<Renamed, String> {
    let path = match field {
        Some(f) => format!("/fields/{coll}/{f}/rename"),
        None => format!("/collections/{coll}/rename"),
    };
    let query = if preview { "?preview=true" } else { "" };
    let body = RenameBody {
        to: to.to_string(),
        alias_days,
    };
    send(st, "POST", &format!("{path}{query}"), &body).await
}

/// `GET /model/export`: every collection, field and index, as the file a person keeps (issue #459).
pub async fn export_model(st: AppState) -> Result<serde_json::Value, String> {
    read(st, "/model/export").await
}

/// `POST /model/import?preview=true`: the SQL a model import would run and the collections it would leave (issue #459).
pub async fn preview_import(
    st: AppState,
    export: &serde_json::Value,
) -> Result<headla_wire::model_import::ModelImportPreview, String> {
    send(st, "POST", "/model/import?preview=true", export).await
}

/// `POST /model/import`: make what the project lacks of a model export, in one transaction (issue #459).
pub async fn import_model(
    st: AppState,
    export: &serde_json::Value,
) -> Result<headla_wire::model_import::ModelImported, String> {
    send(st, "POST", "/model/import", export).await
}
