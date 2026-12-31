//! The shapes the OpenAPI document shares between routes (issue #562): the answer envelopes (`{"data": …}` and the counted list,
//! typed with the shape of a system route since issue #718),
//! the problem details of an error answer (`docs/problems.md`), and the free-form bodies of the routes whose input is a project's
//! own fields (an item, a change of a role). A route with a typed body names its own type (a `headla-wire` shape) instead.
//!
//! These types are only descriptions: no handler builds them. What a handler really sends is built by `http::reply` and
//! `http::problem`, and the tests of those modules hold the shapes; `tests/openapi_golden.rs` holds what the document says.

use serde_json::Value;
use utoipa::openapi::schema::{
    AnyOfBuilder, ArrayBuilder, ObjectBuilder, OneOfBuilder, Schema, Type,
};
use utoipa::openapi::{OpenApi, RefOr};
use utoipa::{PartialSchema, ToSchema};

/// `{"data": …}`: the answer of an item or file route. What `data` holds is the project's own fields, described by the route's
/// answer text; every other route names its shape with `envelope::Data`.
#[derive(Debug, ToSchema)]
#[schema(as = Data)]
pub struct ItemData {
    pub data: Value,
}

/// `{"data": […]}`: a list of things that hold the project's own fields (the versions of an item, the changes set for it), described by the
/// route's answer text.
// Every other list names its shape with `envelope::List`.
#[derive(Debug, ToSchema)]
#[schema(as = List)]
pub struct ItemList {
    pub data: Vec<Value>,
}

/// `{"data": …, "rights": {…}}`: one item (`GET /items/{collection}/{id}`), with the rights asked for with `rights` beside it
/// (left out when none were asked for).
#[derive(Debug, ToSchema)]
pub struct OneItem {
    pub data: Value,
    #[schema(nullable = false)]
    pub rights: Option<headla_wire::items::ItemRights>,
}

/// `{"data": […], "count": {…}}`: a list of items or files, with the counts asked for with `count` (left out when none was
/// asked for).
#[derive(Debug, ToSchema)]
#[schema(as = Listed)]
pub struct ItemsListed {
    #[schema(inline)]
    pub data: ItemsOrOne,
    #[schema(nullable = false)]
    pub count: Option<Counts>,
    /// With `after`: the cursor of the next page (`after=<next>`), null after the last page; left out without `after`.
    pub next: Option<String>,
}

/// The items; for a collection that holds one item, that item alone
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum ItemsOrOne {
    One(Object),
    Many(Vec<Object>),
}

/// The counts of a list: `all` (every entry the caller may read), `matching` (the entries the filter and search find) and
/// `estimate` (about as many as `matching`, from the database's statistics: fast on any size).
#[derive(Debug, ToSchema)]
pub struct Counts {
    #[schema(nullable = false)]
    pub all: Option<i64>,
    #[schema(nullable = false)]
    pub matching: Option<i64>,
    #[schema(nullable = false)]
    pub estimate: Option<i64>,
}

/// An error answer: problem details (RFC 9457), `application/problem+json`. Match on `code`, never on `detail`.
#[derive(Debug, ToSchema)]
pub struct Problem {
    /// `https://headla.com/problems/` and the code in kebab case.
    #[schema(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    /// The path of the request that failed.
    #[schema(nullable = false)]
    pub instance: Option<String>,
    /// A stable code in `UPPER_SNAKE_CASE`.
    pub code: String,
    /// Only on a server error: the request's reference, which is also in the server log.
    #[schema(nullable = false)]
    pub reference: Option<String>,
    /// One entry per field that is not valid; empty for every other problem.
    pub errors: Vec<FieldProblem>,
}

/// Why one field of a request is not valid.
#[derive(Debug, ToSchema)]
pub struct FieldProblem {
    pub field: String,
    pub message: String,
    pub code: String,
}

/// A text that is one of `list`: how a query parameter with a fixed set of values (a job's state, an action) is described.
pub fn words(list: &[&str], description: &str) -> RefOr<Schema> {
    let mut one = ObjectBuilder::new().schema_type(Type::String);
    one = one.enum_values(Some(list.iter().copied()));
    one.description(Some(description)).into()
}

/// Describe the member `member` of the shared shape `shape` as `schema`: for a shape of `headla-wire`, which does not know the words
/// that `headla-core` takes there.
pub fn describe(doc: &mut OpenApi, shape: &str, member: &str, schema: RefOr<Schema>) {
    let shapes = doc.components.as_mut().map(|c| &mut c.schemas);
    if let Some(RefOr::T(Schema::Object(object))) = shapes.and_then(|s| s.get_mut(shape)) {
        object.properties.insert(member.into(), schema);
    }
}

/// A JSON object whose members are the fields to set, by their names in the project.
#[derive(Debug)]
pub struct Object;

impl PartialSchema for Object {
    fn schema() -> RefOr<Schema> {
        let any = ObjectBuilder::new().schema_type(Type::Object);
        any.description(Some("A JSON object: the fields to set, by name"))
            .into()
    }
}

impl ToSchema for Object {}

/// One item as an object, or several as a list of objects.
#[derive(Debug)]
pub struct ItemsInput;

impl PartialSchema for ItemsInput {
    fn schema() -> RefOr<Schema> {
        let one = || ObjectBuilder::new().schema_type(Type::Object);
        let many = ArrayBuilder::new().items(one());
        let either = OneOfBuilder::new().item(one()).item(many);
        either
            .description(Some("One item, or a list of items"))
            .into()
    }
}

impl ToSchema for ItemsInput {}

/// The body of `PATCH /items/{collection}`: a list of items that each carry their `id`, the same change for several keys
/// (`{"keys": [...], "data": {...}}`), or, for a collection that holds one item, that item's fields. `anyOf`, not `oneOf`: the
/// fields of a single item are any object, so a `{"keys", "data"}` body matches that form too.
#[derive(Debug)]
pub struct BatchUpdate;

impl PartialSchema for BatchUpdate {
    fn schema() -> RefOr<Schema> {
        let one = || ObjectBuilder::new().schema_type(Type::Object);
        let with_id = ArrayBuilder::new().items(one().required("id"));
        let keys = ArrayBuilder::new().items(key());
        let same = one().property("keys", keys).property("data", one());
        let same = same.required("keys").required("data");
        let either = AnyOfBuilder::new().item(with_id).item(same).item(one());
        let text = "Items that each carry their `id`, `{\"keys\": [...], \"data\": {...}}`, or the fields of a single item";
        either.description(Some(text)).into()
    }
}

impl ToSchema for BatchUpdate {}

/// A key of an item: a whole number or a UUID.
fn key() -> OneOfBuilder {
    OneOfBuilder::new()
        .item(ObjectBuilder::new().schema_type(Type::Integer))
        .item(ObjectBuilder::new().schema_type(Type::String))
}

/// The keys of the items to delete: a list, or `{"keys": [...]}`. A key is a whole number or a UUID.
#[derive(Debug)]
pub struct Keys;

impl PartialSchema for Keys {
    fn schema() -> RefOr<Schema> {
        let list = || ArrayBuilder::new().items(key());
        let wrapped = ObjectBuilder::new()
            .property("keys", list())
            .required("keys");
        let either = OneOfBuilder::new().item(list()).item(wrapped);
        either.description(Some("The keys of the items")).into()
    }
}

impl ToSchema for Keys {}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_of<T: PartialSchema>() -> Value {
        serde_json::to_value(T::schema()).unwrap_or_default()
    }

    #[test]
    fn a_problem_names_its_kind_type_as_the_document_does() {
        let problem = json_of::<Problem>();
        assert!(problem["properties"]["type"].is_object(), "{problem}");
        assert!(problem["properties"].get("kind").is_none());
        let required = problem["required"].as_array().cloned().unwrap_or_default();
        assert!(required.contains(&"code".into()) && !required.contains(&"reference".into()));
    }

    #[test]
    fn the_free_form_bodies_take_an_object_or_a_list() {
        assert_eq!(json_of::<Object>()["type"], "object");
        assert_eq!(
            json_of::<ItemsInput>()["oneOf"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(json_of::<Keys>()["oneOf"][1]["required"][0], "keys");
    }
}
