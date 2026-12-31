//! What the collection model page does: save and delete fields, save the
//! collection's settings, delete the collection.

use super::field_bodies::{field_body, field_change, parse_default};
use super::field_editor::FieldDraft;
use super::order_save::save_latest;
use crate::app::state::{AppState, Schema};
use crate::features::model;
use crate::features::model::api as model_api;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::model::id_types::KeyKind;
use headla_core::model::recipes;
use headla_wire::model_change::{CollectionChange, CollectionMetaChange, NewRelation};
use headla_wire::model_field::FieldBody;

/// Does the draft make a relation through its recipe (a one-to-many or a many-to-many) instead of a field?
pub fn is_relation_recipe(d: &FieldDraft) -> bool {
    d.editing.is_none() && recipes::kind(&d.kind).is_some_and(|r| r.through_relations())
}

/// What a new field makes: a field of the collection, or a relation of a recipe.
pub enum NewRequest {
    Field(Box<FieldBody>),
    Relation(Box<NewRelation>),
}

/// The text of a box, or none when it is empty.
fn some(t: &str) -> Option<String> {
    Some(t.trim().to_string()).filter(|t| !t.is_empty())
}

/// The kind of key a link of the draft holds (issues #977, #1028). A saved field of `coll`: the kind the server gave it, also when
/// the admin does not see the collection it points at. A new link: the kind of the collection picked, one the form offers.
pub fn link_of(schema: Option<&Schema>, coll: &str, d: &FieldDraft) -> Option<KeyKind> {
    let schema = schema?;
    match &d.editing {
        Some(name) => {
            schema
                .collection(coll)?
                .fields
                .iter()
                .find(|f| &f.field == name)?
                .related_key
        }
        None => schema.collection(&d.related).map(|c| c.key_kind()),
    }
}

/// [`link_of`] in the schema the admin has loaded.
fn link_in(st: AppState, coll: &str, d: &FieldDraft) -> Option<KeyKind> {
    link_of(st.schema.read().as_ref(), coll, d)
}

/// What a new field or relation posts: a field of the collection, or a relation of a recipe. `link` is the kind of key of the
/// collection a link points at ([`parse_default`]).
pub fn new_request(
    coll: &str,
    d: &FieldDraft,
    link: Option<KeyKind>,
) -> Result<NewRequest, String> {
    if is_relation_recipe(d) {
        return Ok(NewRequest::Relation(Box::new(NewRelation {
            kind: d.kind.clone(),
            collection: coll.to_string(),
            related: d.related.clone(),
            field: some(&d.rel_field),
            junction: some(&d.junction),
            alias: some(&d.alias),
            required: d.required,
            on_delete: some(&d.on_delete),
        })));
    }
    let default = parse_default(&d.default, &d.kind, link)?;
    Ok(NewRequest::Field(Box::new(field_body(d, default))))
}

/// After a field or a relation was saved: the sheet closes, a toast says so and the schema is read again; else the error shows.
async fn saved<T>(
    st: AppState,
    made: Result<T, String>,
    mut draft: Signal<Option<FieldDraft>>,
    mut error: Signal<String>,
) {
    match made {
        Ok(_) => {
            draft.set(None);
            st.notify(t!("model-model-field-saved"), false);
            st.reload_schema().await;
        }
        Err(e) => error.set(e),
    }
}

pub fn save_field(
    st: AppState,
    coll: String,
    draft: Signal<Option<FieldDraft>>,
    mut error: Signal<String>,
) {
    let Some(d) = draft() else { return };
    let link = link_in(st, &coll, &d);
    if d.editing.is_none() {
        let request = match new_request(&coll, &d, link) {
            Ok(r) => r,
            Err(e) => return error.set(e),
        };
        spawn(async move {
            let made = match &request {
                NewRequest::Relation(body) => model_api::create_relation(st, body).await,
                NewRequest::Field(body) => model_api::create_field(st, &coll, body).await,
            };
            saved(st, made, draft, error).await;
        });
        return;
    }
    let default = match parse_default(&d.default, &d.kind, link) {
        Ok(v) => v,
        Err(e) => return error.set(e),
    };
    let body = field_change(&coll, &d, default);
    let field = d.editing.clone().unwrap_or_default();
    spawn(async move {
        let made = model_api::change_field(st, &coll, &field, &body).await;
        saved(st, made, draft, error).await;
    });
}

/// Show the SQL the new field or relation would run, without making it.
pub fn preview_field(
    st: AppState,
    coll: String,
    draft: Signal<Option<FieldDraft>>,
    (mut error, sql): (Signal<String>, Signal<Vec<String>>),
) {
    let Some(d) = draft() else { return };
    let request = match new_request(&coll, &d, link_in(st, &coll, &d)) {
        Ok(r) => r,
        Err(e) => return error.set(e),
    };
    spawn(async move {
        let asked = match &request {
            NewRequest::Relation(body) => model_api::preview(st, "/relations", body).await,
            NewRequest::Field(body) => {
                model_api::preview(st, &format!("/fields/{coll}"), body).await
            }
        };
        model_api::show(asked, (sql, error));
    });
}

/// Put the fields of `coll` in `order` with one save. The order shows at once (`pending`) and goes on showing until the server has
/// answered; a refused save puts the stored order back and says why (issue #490).
pub fn move_field(
    st: AppState,
    coll: String,
    order: Vec<String>,
    pending: Signal<Option<Vec<String>>>,
) {
    let key = format!("fields.{coll}");
    save_latest(st, key, pending, order, move |order| {
        let coll = coll.clone();
        async move { model_api::reorder_fields(st, &coll, &order).await }
    });
}

pub fn delete_field(st: AppState, coll: String, mut confirm: Signal<Option<String>>) {
    let Some(f) = confirm() else { return };
    confirm.set(None);
    spawn(async move {
        match model_api::delete_field(st, &coll, &f).await {
            Ok(_) => {
                st.notify(t!("model-model-field-deleted"), false);
                st.reload_schema().await;
            }
            Err(e) => st.notify(e, true),
        }
    });
}

pub fn delete_collection(st: AppState, coll: String, mut confirm: Signal<bool>) {
    confirm.set(false);
    spawn(async move {
        match model_api::delete_collection(st, &coll).await {
            Ok(_) => {
                st.notify(t!("model-model-collection-deleted"), false);
                st.reload_schema().await;
                st.navigate(Route::Model(model::Route::Index));
            }
            Err(e) => st.notify(e, true),
        }
    });
}

pub fn save_settings(
    st: AppState,
    coll: String,
    look: (String, String),
    (description, label): (String, String),
    (title_field, group, sort): (String, String, String),
    (singular, plural): (String, String),
    // Sent only when they changed: the ID type of new items and the search language (issue #293), whose change builds indexes again.
    (id_type, search_language): (Option<String>, Option<String>),
) {
    let (icon, color) = look;
    let body = CollectionChange {
        meta: CollectionMetaChange {
            icon: Some(icon),
            color: Some(color),
            description: Some(description),
            label: Some(label),
            is_single: None,
            group: Some(group),
            sort: sort.trim().parse().ok(),
            singular: Some(singular),
            plural: Some(plural),
            title_field: Some((!title_field.is_empty()).then_some(title_field)),
            id_type,
            search_language,
        },
    };
    spawn(async move {
        match model_api::update_collection(st, &coll, &body).await {
            Ok(_) => {
                st.notify(t!("model-model-collection-settings-saved"), false);
                st.reload_schema().await;
            }
            Err(e) => st.notify(e, true),
        }
    });
}

#[cfg(test)]
#[path = "actions_layout_tests.rs"]
mod layout_tests;
#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
