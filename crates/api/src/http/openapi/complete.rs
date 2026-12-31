//! The parts of the OpenAPI document that follow one rule for every route (issue #562), written here once instead of in 126
//! annotations: the ID of the operation (`operation_id.rs`), the token scheme, and the problem details (`docs/problems.md`) of the errors.
//!
//! Every operation gets a `default` problem answer (any status it does not list, such as 413 for a body over the limit or 503
//! during the first-run setup), and the statuses its own description implies: 400 when it reads a body or query parameters,
//! 415 (naming the media types its body takes) when it reads a body, 401 and 403 when it reads the token (but for
//! `/server/info`, which answers everybody), 404 when its path names something, and 429 unless the general rate limit does not count it. An error answer a handler lists itself gets the problem schema too.
//!
//! A request body is required exactly when the route refuses a request without it (issue #717): the annotation says
//! `request_body = T` for a route that reads `JsonBody` or `Multipart` (answered 400 `INVALID_BODY` without a body), and
//! `request_body = Option<T>` for one that reads `OptionalJson`. This hook writes `required: false` on the second kind and
//! describes its schema as `T` alone, and leaves the mark of any other body as utoipa wrote it (issue #816). The arch rule
//! `crates/arch/src/openapi_inputs.rs` checks each annotation against its handler, and `openapi_inputs/marks.rs` checks each
//! mark in the document.

use crate::http::middleware::UNCOUNTED;
use utoipa::openapi::content::Content;
use utoipa::openapi::path::{Operation, ParameterIn};
use utoipa::openapi::request_body::RequestBody;
use utoipa::openapi::response::Response;
use utoipa::openapi::schema::{Ref, Schema, SchemaType, Type};
use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa::openapi::{OpenApi, RefOr, Required};

/// The media type of an error answer.
const PROBLEM: &str = crate::http::problem::CONTENT_TYPE;

/// The name of the token scheme the annotations name in `security(("bearer" = []), ())`.
const BEARER: &str = "bearer";

/// The one route that reads the token and refuses nobody: a refused token gets the public answer (issue #1374).
const ANSWERS_ALL: &str = "/server/info";

/// A problem answer with this description.
fn problem(description: &str) -> RefOr<Response> {
    let schema = Ref::from_schema_name("Problem");
    let mut answer = Response::new(description);
    answer
        .content
        .insert(PROBLEM.into(), RefOr::T(Content::new(Some(schema))));
    RefOr::T(answer)
}

/// The text of the 415 answer of an operation that reads a body: the media types the body takes.
fn wrong_media(op: &Operation) -> String {
    let media = op.request_body.as_ref().map(|b| match b {
        RefOr::T(b) => b.content.keys().cloned().collect::<Vec<_>>().join(" or "),
        RefOr::Ref(_) => String::new(),
    });
    let media = media.filter(|m| !m.is_empty());
    format!(
        "The body is not {}",
        media.as_deref().unwrap_or("application/json")
    )
}

/// The text of the 404 answer of an operation at `path`: what lies below `/items`, and the export, also refuse a system collection (issue #1378).
fn none_there(path: &str) -> &'static str {
    if path.starts_with("/items/") || path.starts_with("/export/") {
        "There is no such entry, or the collection is a system collection (`system` in `GET /collections`): it has a route of its own, \
         such as `/files`, and the problem names it"
    } else {
        "There is no such entry"
    }
}

/// The error statuses an operation at `path` gives, by what it reads.
fn implied(path: &str, op: &Operation) -> Vec<(&'static str, String)> {
    let params = op.parameters.iter().flatten();
    let place = |p: &RefOr<_>, at: ParameterIn| matches!(p, RefOr::T(utoipa::openapi::path::Parameter { parameter_in, .. }) if *parameter_in == at);
    let reads_query = params.clone().any(|p| place(p, ParameterIn::Query));
    let names_one = params.clone().any(|p| place(p, ParameterIn::Path));
    let body = op.request_body.is_some();
    let mut out = vec![];
    if body || reads_query {
        out.push(("400", "The body or a query parameter is not valid".into()));
    }
    if op.security.is_some() && path != ANSWERS_ALL {
        out.push(("401", "The token is not valid or ran out".into()));
        out.push(("403", "The caller may not do this".into()));
    }
    if names_one {
        out.push(("404", none_there(path).into()));
    }
    if body {
        out.push(("415", wrong_media(op)));
    }
    if path != UNCOUNTED {
        out.push((
            "429",
            "Too many requests: wait the seconds of `Retry-After`".into(),
        ));
    }
    out
}

/// Is this schema the JSON `null`?
fn is_null(schema: &RefOr<Schema>) -> bool {
    matches!(schema, RefOr::T(Schema::Object(o)) if o.schema_type == SchemaType::Type(Type::Null))
}

/// The `T` of the pair `oneOf [T, null]` that utoipa writes for a body the annotation names as `Option<T>`; `None` for any other
/// schema.
fn unwrapped(schema: Option<&RefOr<Schema>>) -> Option<RefOr<Schema>> {
    let Some(RefOr::T(Schema::OneOf(one))) = schema else {
        return None;
    };
    let mut kept = one.items.iter().filter(|s| !is_null(s));
    let alone = kept.next().filter(|_| kept.next().is_none());
    alone.filter(|_| one.items.len() == 2).cloned()
}

/// Mark a body: one the annotation names as `Option<T>` (the `oneOf [T, null]` pair) may be left out, so it is not required,
/// and its schema is `T`. The `null` utoipa adds beside `T` is not true: a request may leave the body out, but a JSON `null`
/// body is refused. Any other body keeps the mark its annotation gave (issue #816): a body of one type is never made optional.
fn mark(body: &mut RequestBody) {
    if body.required == Some(Required::True) {
        return;
    }
    let mut optional = false;
    for content in body.content.values_mut() {
        let RefOr::T(content) = content else {
            continue;
        };
        if let Some(alone) = unwrapped(content.schema.as_ref()) {
            content.schema = Some(alone);
            optional = true;
        }
    }
    if optional {
        body.required = Some(Required::False);
    }
}

/// Complete one operation: the mark of its request body, and its error answers.
fn complete(path: &str, op: &mut Operation) {
    if let Some(RefOr::T(body)) = op.request_body.as_mut() {
        mark(body);
    }
    let listed = implied(path, op);
    let answers = &mut op.responses.responses;
    for (status, description) in listed {
        answers
            .entry(status.into())
            .or_insert_with(|| problem(&description));
    }
    answers.insert("default".into(), problem("Any other problem"));
    for (status, answer) in answers.iter_mut() {
        let error = !status.starts_with('2') && !status.starts_with('3');
        if let (true, RefOr::T(a)) = (error, answer) {
            if a.content.is_empty() {
                let schema = Ref::from_schema_name("Problem");
                a.content
                    .insert(PROBLEM.into(), RefOr::T(Content::new(Some(schema))));
            }
        }
    }
}

/// The document's hook: the token scheme, and the ID and the error answers of every operation.
#[derive(Debug)]
pub struct Complete;

impl utoipa::Modify for Complete {
    fn modify(&self, doc: &mut OpenApi) {
        let scheme = SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer));
        let components = doc.components.get_or_insert_with(Default::default);
        components.add_security_scheme(BEARER, scheme);
        for (path, item) in doc.paths.paths.iter_mut() {
            let ops = [
                ("get", &mut item.get),
                ("put", &mut item.put),
                ("post", &mut item.post),
                ("delete", &mut item.delete),
                ("patch", &mut item.patch),
            ];
            for (method, op) in ops {
                let Some(op) = op else { continue };
                super::operation_id::name(method, path, op, components);
                complete(path, op);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use utoipa::openapi::path::{OperationBuilder, ParameterBuilder};
    use utoipa::openapi::request_body::RequestBodyBuilder;
    use utoipa::openapi::schema::{ObjectBuilder, OneOfBuilder};
    use utoipa::openapi::security::SecurityRequirement;

    fn statuses(op: &Operation) -> Vec<String> {
        op.responses.responses.keys().cloned().collect()
    }

    #[test]
    fn the_statuses_follow_what_the_operation_reads() {
        let path = ParameterBuilder::new()
            .name("id")
            .parameter_in(ParameterIn::Path);
        let mut op = OperationBuilder::new()
            .parameter(path)
            .request_body(Some(RequestBody::new()))
            .security(SecurityRequirement::new(BEARER, Vec::<String>::new()))
            .build();
        complete("/things/{id}", &mut op);
        assert_eq!(
            statuses(&op),
            ["400", "401", "403", "404", "415", "429", "default"]
        );
        // A body that is not the `Option<T>` pair keeps the mark the annotation gave: none here (issue #816).
        let body = serde_json::to_value(&op.request_body).unwrap_or_default();
        assert_eq!(body.get("required"), None, "{body}");
        let mut ping = OperationBuilder::new().build();
        complete(UNCOUNTED, &mut ping);
        assert_eq!(statuses(&ping), ["default"]);
        let mut info = OperationBuilder::new()
            .security(SecurityRequirement::new(BEARER, Vec::<String>::new()))
            .build();
        complete(ANSWERS_ALL, &mut info);
        assert_eq!(statuses(&info), ["429", "default"]);
    }

    // Closest test: `the_statuses_follow_what_the_operation_reads`, which checks which statuses an operation gets; this checks
    // the text of one of them for another body type, and that test's operation reads JSON.
    #[test]
    fn the_415_answer_names_the_media_type_the_body_takes() {
        let form = utoipa::openapi::request_body::RequestBodyBuilder::new()
            .content("multipart/form-data", Content::new(None::<Ref>))
            .build();
        let mut op = OperationBuilder::new().request_body(Some(form)).build();
        complete("/upload", &mut op);
        let Some(RefOr::T(wrong)) = op.responses.responses.get("415") else {
            panic!("no 415 answer");
        };
        assert_eq!(wrong.description, "The body is not multipart/form-data");
    }

    #[test]
    fn an_error_a_handler_lists_keeps_its_text_and_gets_the_problem_schema() {
        let mut op = OperationBuilder::new()
            .response("409", Response::new("Taken"))
            .build();
        complete("/x", &mut op);
        let Some(RefOr::T(taken)) = op.responses.responses.get("409") else {
            panic!("the 409 answer is gone");
        };
        assert_eq!(taken.description, "Taken");
        assert!(taken.content.contains_key(PROBLEM));
    }

    // Closest test: `the_statuses_follow_what_the_operation_reads`, which completes a body without a mark; this one plants the two
    // marks the annotations give (`request_body = T` and `request_body = Option<T>`), and that test is about the error answers.
    #[test]
    fn a_body_is_required_unless_it_may_be_left_out_and_then_it_is_not_null() {
        let body = |schema: RefOr<Schema>, required| {
            let content = Content::new(Some(schema));
            let body = RequestBodyBuilder::new().content("application/json", content);
            let mut op = OperationBuilder::new()
                .request_body(Some(body.required(required).build()))
                .build();
            complete("/auth/sessions", &mut op);
            serde_json::to_value(&op.request_body).unwrap_or_default()
        };
        let proof = || RefOr::Ref(Ref::from_schema_name("Reauth"));
        let null = ObjectBuilder::new().schema_type(Type::Null).build();
        let or_null = OneOfBuilder::new().item(proof()).item(null).build();
        let optional = body(RefOr::T(Schema::OneOf(or_null)), None);
        assert_eq!(optional["required"], false);
        let schema = &optional["content"]["application/json"]["schema"];
        assert_eq!(schema["$ref"], "#/components/schemas/Reauth", "{schema}");
        let needed = body(proof(), Some(Required::True));
        assert_eq!(needed["required"], true);
        // A body of one type whose annotation left `required` out is not made optional: only the `Option<T>` pair is (#816).
        let unmarked = body(proof(), None);
        assert_eq!(unmarked.get("required"), None, "{unmarked}");
        // Only the pair utoipa writes for `Option<T>` is rewritten; any other `oneOf` stays as the annotation wrote it.
        let other = || RefOr::Ref(Ref::from_schema_name("Other"));
        let null = || {
            RefOr::T(Schema::Object(
                ObjectBuilder::new().schema_type(Type::Null).build(),
            ))
        };
        for items in [[proof(), other(), null()], [proof(), null(), null()]] {
            let three = items
                .into_iter()
                .fold(OneOfBuilder::new(), |b, i| b.item(i));
            let three = three.build();
            let kept = body(RefOr::T(Schema::OneOf(three)), None);
            let schema = &kept["content"]["application/json"]["schema"];
            assert_eq!(
                schema["oneOf"].as_array().map(Vec::len),
                Some(3),
                "{schema}"
            );
        }
    }
}
