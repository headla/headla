//! Every model route answers from the caller's model view (issue #577), over the real tree and on planted text. Closest existing test:
//! `superuser.rs`, which also finds a forbidden call in the API and service code; it holds the writes of one flag, and this rule reads
//! the handlers and what their answers are made of, so it is a rule of its own.

use headla_arch::model_routes::{model_handlers, unfiltered};
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_model_route_answers_from_the_model_view() {
    assert_eq!(unfiltered(&rust_sources()), Vec::<String>::new());
}

#[test]
fn the_scan_finds_every_handler_that_answers_with_the_model() {
    let dir = "crates/api/src/model/handlers";
    let want: Vec<String> = [
        "collections.rs::list",
        "collections.rs::read",
        "collections.rs::create",
        "collections.rs::reorder",
        "collections.rs::update",
        "fields.rs::list",
        "fields.rs::of_collection",
        "fields.rs::read",
        "fields.rs::create",
        "fields.rs::reorder",
        "fields.rs::update",
        "mod.rs::list_relations",
        "mod.rs::model_export",
        "rename.rs::collection",
        "rename.rs::field",
    ]
    .iter()
    .map(|h| format!("{dir}/{h}"))
    .collect();
    let mut found = model_handlers(&rust_sources());
    found.sort();
    let mut want = want;
    want.sort();
    assert_eq!(found, want);
}

/// Issue #743: a raw read split over lines (`split`), one inside an `impl` block (`inner`), a private handler, and a handler that
/// calls the view but answers from other model data (`wrong`) are found; an answer made from the view through a variable (`chained`)
/// or a `.find(` on the view itself (`found`) is not.
#[test]
fn planted_answers_without_the_view_are_found() {
    let found = unfiltered(&[
        file(
            "crates/api/src/model/handlers/planted.rs",
            "fn one(c: &SeenCollection) -> Value {\n    field_json(&c.collection, c.fields().next())\n}\n\
             pub async fn viewed(s: State) -> Reply {\n    let c = s.services.schema.model_view_of(&n, &acc).await?;\n    one(&c)\n}\n\
             pub async fn raw(s: State) -> Reply {\n    let c = s.services.schema.find(&n).await?;\n    collection_json(&c)\n}\n\
             pub async fn helper(s: State) -> Reply {\n    // .model_view in a comment does not count\n    one(&c)\n}\n\
             pub async fn other(s: State) -> Reply {\n    Reply::data(my_field_json(1))\n}\n\
             pub async fn listed(s: State) -> Reply {\n    list.iter().map(collection_json)\n}\n\
             async fn split(s: State) -> Reply {\n    let c = s\n        .services\n        .schema\n        .find(&n)\n        .await?;\n    collection_json(&c)\n}\n\
             pub async fn wrong(s: State) -> Reply {\n    let _seen = s.services.schema.model_view(&acc).await?;\n    let c = s.services.other.model(&n);\n    collection_json(&c)\n}\n\
             pub async fn chained(s: State) -> Reply {\n    let all = s.services.schema.model_view(&acc).await?;\n    let firsts = all.iter().take(1);\n    firsts.map(collection_json)\n}\n\
             pub async fn found(s: State) -> Reply {\n    s.services.schema.model_view(&acc).await?.into_iter().find(|c| c.collection == n).map(collection_json)\n}\n\
             impl Handlers {\n    pub(crate) fn inner(&self) -> Value {\n        self.schema.find(&n)\n    }\n}\n\
             #[cfg(test)]\nmod tests {\n    pub async fn t() { field_json(x) }\n}\n",
        ),
        file(
            "crates/api/src/model/dto.rs",
            "pub fn field_json(coll: &str, f: &Field) -> Value {\n}\npub fn collection_json(c: &SeenCollection) -> Value {\n}\n",
        ),
        // Outside the API nothing is read.
        file("crates/services/src/model/mod.rs", "pub async fn x() { schema.find(n); field_json(c) }\n"),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/api/src/model/handlers/planted.rs::raw answers with model data without the model view",
            "crates/api/src/model/handlers/planted.rs::helper answers with model data without the model view",
            "crates/api/src/model/handlers/planted.rs::listed answers with model data without the model view",
            "crates/api/src/model/handlers/planted.rs::split answers with model data without the model view",
            "crates/api/src/model/handlers/planted.rs::wrong answers with model data without the model view",
            "crates/api/src/model/handlers/planted.rs::raw reads the raw model",
            "crates/api/src/model/handlers/planted.rs::split reads the raw model",
            "crates/api/src/model/handlers/planted.rs::inner reads the raw model",
            "crates/api/src/model/dto.rs: pub fn field_json(coll: &str, f: &Field) -> Value { takes more than the model view",
        ]
    );
}
