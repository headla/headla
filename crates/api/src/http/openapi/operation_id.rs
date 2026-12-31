//! The `operationId` of every operation, made from its method, its path and its answer (issues #1531, #1564), so no two are alike and no
//! handler names one. The words of the path come first (a parameter as `by_<name>`, a `-` as `_`) and the action last: `roles_list`,
//! `roles_by_id_update`, `items_by_collection_create`. A `POST` to a path that ends in its own action adds none: `auth_login`.
//!
//! A `GET` is a `list` when the `data` of its answer may be a list, and a `read` when not; the spelling of the path says nothing about it.
//! Generated clients name their methods after these IDs, so a change of one breaks them (`docs/upgrades.md`, "The policy").

use utoipa::openapi::path::Operation;
use utoipa::openapi::{Components, RefOr, Schema};

/// Does the word name many things (`roles`)? `tests/openapi_operation_ids.rs` finds a `POST` that this guess names wrongly.
fn many(word: &str) -> bool {
    word.ends_with('s')
}

/// The schema itself, or the shared one it refers to.
fn resolved<'a>(schema: &'a RefOr<Schema>, shared: &'a Components) -> Option<&'a Schema> {
    match schema {
        RefOr::T(schema) => Some(schema),
        RefOr::Ref(to) => match shared.schemas.get(to.ref_location.rsplit('/').next()?)? {
            RefOr::T(schema) => Some(schema),
            RefOr::Ref(_) => None,
        },
    }
}

/// May the `data` of the 200 answer of `op` be a list? A collection that holds one item answers that item, so it may be one of several forms.
fn lists(op: &Operation, shared: &Components) -> bool {
    let is_array = |s: &RefOr<Schema>| matches!(resolved(s, shared), Some(Schema::Array(_)));
    let data_is_list = |answer: &RefOr<Schema>| {
        let Some(Schema::Object(envelope)) = resolved(answer, shared) else {
            return false;
        };
        envelope
            .properties
            .get("data")
            .is_some_and(|data| match resolved(data, shared) {
                Some(Schema::OneOf(forms)) => forms.items.iter().any(is_array),
                _ => is_array(data),
            })
    };
    let Some(RefOr::T(answer)) = op.responses.responses.get("200") else {
        return false;
    };
    let mut schemas = answer.content.values().filter_map(|content| match content {
        RefOr::T(content) => content.schema.as_ref(),
        RefOr::Ref(_) => None,
    });
    schemas.any(data_is_list)
}

/// The name in the braces of a path parameter.
fn parameter(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

/// Does a `POST` to these segments make a new thing? Else the last word of the path is the action (`/auth/login`).
fn creates(segments: &[&str]) -> bool {
    let mut words = segments.iter().filter(|s| parameter(s).is_none());
    let only = words.clone().count() == 1;
    only || words.next_back().is_some_and(|last| many(last))
}

/// Give `op`, the operation `method` (as the document writes it, `get`) of `path`, its ID; `shared` holds the shapes its answer refers to.
pub(super) fn name(method: &str, path: &str, op: &mut Operation, shared: &Components) {
    op.operation_id = Some(operation_id(method, path, lists(op, shared)));
}

/// The ID of the operation `method` of `path`, which answers a list or not.
fn operation_id(method: &str, path: &str, list: bool) -> String {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let action = match method {
        "get" if list => Some("list"),
        "get" => Some("read"),
        "post" if creates(&segments) => Some("create"),
        "post" => None,
        "put" => Some("set"),
        "patch" => Some("update"),
        other => Some(other),
    };
    let named = segments.iter().map(|s| match parameter(s) {
        Some(name) => format!("by_{name}"),
        None => s.replace('-', "_"),
    });
    let root = segments.is_empty().then(|| "root".to_string());
    let words = root.into_iter().chain(named);
    let all: Vec<String> = words.chain(action.map(str::to_string)).collect();
    all.join("_")
}

#[cfg(test)]
mod tests {
    use super::operation_id;

    // Closest test: `no_operation_id_stands_twice` in `tests/openapi_operation_ids.rs`, which holds the IDs of the whole document apart;
    // this one holds the rule to written examples, which that test does not know.
    #[test]
    fn an_id_is_the_words_of_the_path_and_the_action() {
        for (method, path, list, id) in [
            ("get", "/", false, "root_read"),
            ("get", "/roles", true, "roles_list"),
            ("get", "/activity", true, "activity_list"),
            ("get", "/server/status", false, "server_status_read"),
            ("get", "/settings", false, "settings_read"),
            ("get", "/system/access", false, "system_access_read"),
            (
                "get",
                "/export/{collection}",
                false,
                "export_by_collection_read",
            ),
            (
                "get",
                "/collections/{collection}",
                false,
                "collections_by_collection_read",
            ),
            ("post", "/roles", false, "roles_create"),
            ("get", "/roles/{id}", false, "roles_by_id_read"),
            ("patch", "/roles/{id}", false, "roles_by_id_update"),
            ("delete", "/roles/{id}", false, "roles_by_id_delete"),
            ("put", "/collections", true, "collections_set"),
            ("get", "/access-policies", true, "access_policies_list"),
            (
                "get",
                "/items/{collection}",
                true,
                "items_by_collection_list",
            ),
            (
                "post",
                "/items/{collection}",
                true,
                "items_by_collection_create",
            ),
            ("post", "/setup", false, "setup_create"),
            ("post", "/auth/login", false, "auth_login"),
            ("post", "/auth/2fa/codes", false, "auth_2fa_codes_create"),
            ("post", "/users/invite", false, "users_invite"),
            ("post", "/users/{id}/invite", false, "users_by_id_invite"),
        ] {
            assert_eq!(operation_id(method, path, list), id, "{method} {path}");
        }
    }
}
