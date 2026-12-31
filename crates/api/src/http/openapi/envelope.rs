//! The envelopes of the answers of the system routes (issue #718): `{"data": T}`, `{"data": [T…]}` and the counted list
//! `{"data": [T…], "count": {…}}`, where `T` is the `headla-wire` shape the handler sends. A handler names its answer as
//! `body = Data<Shape>`, `List<Shape>` or `Listed<Shape>`, and the document holds `Data_Shape` with a reference to `Shape`.
//!
//! These are written by hand and not derived: a derived generic type puts the whole schema of `T` inside each envelope, so
//! every route that answers a role would repeat the role. Here `data` refers to the one shared schema of `T`, which the
//! envelope adds to the document. The OpenAPI derive builds a generic body through `utoipa::__dev::ComposeSchema`, which is
//! not documented; `utoipa` is pinned to one version (`=6.0.0`, with `utoipa-gen` 6.0.1 in `Cargo.lock`), and the test
//! `the_envelopes_are_written_for_the_locked_utoipa` below fails if either changes.
//!
//! Like `schemas.rs`, these types are only descriptions: no handler builds them.

use super::schemas::Counts;
use std::borrow::Cow;
use std::marker::PhantomData;
use utoipa::openapi::schema::{ArrayBuilder, ObjectBuilder, Ref, Schema, Type};
use utoipa::openapi::RefOr;
use utoipa::ToSchema;

/// The schemas an envelope adds to the document.
type Found = Vec<(String, RefOr<Schema>)>;

/// The reference to the shared schema of `T`.
fn reference<T: ToSchema>() -> RefOr<Schema> {
    Ref::from_schema_name(T::name()).into()
}

/// `T` itself and the schemas it refers to.
fn shape_and_its_parts<T: ToSchema>(out: &mut Found) {
    out.push((T::name().into_owned(), T::schema()));
    T::schemas(out);
}

/// An object with a required `data`, described by `text`.
fn envelope(data: impl Into<RefOr<Schema>>, text: &str) -> ObjectBuilder {
    let object = ObjectBuilder::new().schema_type(Type::Object);
    let object = object.property("data", data).required("data");
    object.description(Some(text))
}

/// The answers whose `data` is a list of `T`.
fn list_of<T: ToSchema>() -> ArrayBuilder {
    ArrayBuilder::new().items(reference::<T>())
}

/// Implement the schema traits for an envelope: its name in the document, its schema, and the shape it adds. `utoipa` makes
/// `PartialSchema` of every `ComposeSchema`.
macro_rules! envelope_schema {
    ($envelope:ident, $name:literal, $schema:expr) => {
        impl<T: ToSchema> ToSchema for $envelope<T> {
            fn name() -> Cow<'static, str> {
                Cow::Borrowed($name)
            }

            fn schemas(out: &mut Found) {
                shape_and_its_parts::<T>(out);
            }
        }

        impl<T: ToSchema> utoipa::__dev::ComposeSchema for $envelope<T> {
            fn compose(_: Vec<RefOr<Schema>>) -> RefOr<Schema> {
                $schema
            }
        }
    };
}

/// `{"data": T}`: one shape.
#[derive(Debug)]
pub struct Data<T>(PhantomData<T>);

envelope_schema!(
    Data,
    "Data",
    envelope(
        reference::<T>(),
        "`{\"data\": …}`: the shape the route answers with"
    )
    .into()
);

/// `{"data": [T…]}`: a list of one shape.
#[derive(Debug)]
pub struct List<T>(PhantomData<T>);

envelope_schema!(
    List,
    "List",
    envelope(
        list_of::<T>(),
        "`{\"data\": […]}`: a list of the shape the route answers with"
    )
    .into()
);

/// `{"data": [T…], "count": {…}}`: a list of one shape, with the counts asked for with `count` (left out when none was
/// asked for).
#[derive(Debug)]
pub struct Listed<T>(PhantomData<T>);

envelope_schema!(Listed, "Listed", {
    let text = "`{\"data\": […], \"count\": {…}}`: a list, with the counts asked for with `count`";
    let counts = Ref::from_schema_name(Counts::name());
    envelope(list_of::<T>(), text)
        .property("count", counts)
        .into()
});

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use utoipa::PartialSchema;

    #[derive(ToSchema)]
    #[allow(dead_code)]
    struct Shape {
        id: String,
    }

    fn json_of<T: PartialSchema>() -> Value {
        serde_json::to_value(T::schema()).unwrap_or_default()
    }

    #[test]
    fn an_envelope_refers_to_its_shape_and_adds_it() {
        let shape = json!({"$ref": "#/components/schemas/Shape"});
        assert_eq!(json_of::<Data<Shape>>()["properties"]["data"], shape);
        assert_eq!(
            json_of::<List<Shape>>()["properties"]["data"]["items"],
            shape
        );
        let listed = json_of::<Listed<Shape>>();
        assert_eq!(listed["properties"]["data"]["items"], shape);
        assert_eq!(listed["required"], json!(["data"]));
        assert_eq!(
            listed["properties"]["count"]["$ref"],
            "#/components/schemas/Counts"
        );
        let mut found = vec![];
        <Data<Shape> as ToSchema>::schemas(&mut found);
        let names: Vec<&str> = found.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Shape"]);
        assert_eq!(<List<Shape> as ToSchema>::name(), "List");
    }

    /// The version of the package `name` in the workspace's `Cargo.lock`.
    fn locked(lock: &str, name: &str) -> Option<String> {
        let entry = format!("name = \"{name}\"\nversion = \"");
        let at = lock.find(&entry)? + entry.len();
        lock[at..].split('"').next().map(str::to_string)
    }

    /// Review of #718 (#829): the envelopes implement `utoipa::__dev::ComposeSchema`, which the derive of `utoipa-gen` calls and
    /// no version documents. This test fails when either package moves, so whoever moves them reads this module again (the
    /// golden document and `tests/openapi_answers.rs` then show whether the envelopes still come out right).
    #[test]
    fn the_envelopes_are_written_for_the_locked_utoipa() {
        let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lock = std::fs::read_to_string(root.join("Cargo.lock")).unwrap_or_default();
        assert_eq!(locked(&lock, "utoipa").as_deref(), Some("6.0.0"));
        assert_eq!(locked(&lock, "utoipa-gen").as_deref(), Some("6.0.1"));
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
        assert!(manifest.contains("utoipa = \"=6.0.0\""), "the pin moved");
    }
}
