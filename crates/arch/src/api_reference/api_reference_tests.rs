//! The generator on a small document of its own, so each kind of line has an expected text written by hand.
//!
//! The closest test is `the_reference_pages_are_what_the_document_says` in `crates/arch/tests/api_reference.rs`, which compares the
//! checked-in pages with this same generator: it cannot tell a wrong line that was blessed, so the lines are pinned here.

use super::*;
use serde_json::json;

fn doc(op: Value) -> Value {
    json!({
        "paths": {"/users/{id}": {"patch": op}},
        "components": {"schemas": {
            "Problem": {"type": "object", "properties": {"code": {"type": "string"}}},
            "Data_User": {"type": "object", "properties": {"data": {"$ref": "#/components/schemas/User"}}},
            "User": {"type": "object", "description": "One person\n(issue #12).", "required": ["id"], "properties": {
                "id": {"type": "string"},
                "role": {"oneOf": [{"$ref": "#/components/schemas/Role"}, {"type": "null"}]}}},
            "Role": {"type": "string", "enum": ["a", "b"]},
            "Unused": {"type": "object"},
            "Proof": {"allOf": [{"$ref": "#/components/schemas/User"},
                {"type": "object", "properties": {"code": {"type": "string", "default": "x", "description": "Is it?"},
                "hint": {"type": "string", "default": ""},
                "names": {"type": "array", "items": {"type": "string"}, "minItems": 2}}}]}
        }}
    })
}

fn operation() -> Value {
    json!({
        "tags": ["users"],
        "security": [{"bearer": []}],
        "parameters": [
            {"name": "id", "in": "path", "required": true, "schema": {"type": "string"}},
            {"name": "limit", "in": "query", "description": "How many | at once", "required": false,
             "schema": {"type": "integer", "minimum": 1, "maximum": 20, "default": 5}}
        ],
        "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Proof"}}}},
        "responses": {
            "200": {"description": "The user", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Data_User"}}}},
            "204": {"description": "Nothing"},
            "404": {"description": "No such user", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
            "503": {"description": "Down"},
            "default": {"description": "Any other problem"}
        }
    })
}

/// The page of the people part for one operation and its example.
fn people(op: Value, example: Value) -> String {
    let all = pages(&doc(op), &json!({"PATCH /users/{id}": example}));
    all.into_iter()
        .find(|p| p.path == "docs/reference/api-people.md")
        .map(|p| p.text)
        .unwrap_or_default()
}

const SECTION: &str = r#"## Routes

### `PATCH /users/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |
| `limit` | query | whole number | no | How many \| at once. Default: `5`. At least 1. At most 20. |

**Body** (`application/json`): [Proof](#proof)

**Answers**

* `200`: The user. Holds: object with `data` ([User](#user))
* `204`: Nothing

**Errors**

* `404`: No such user
* `503`: Down

**Example**

```sh
curl -X PATCH https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"code":"it'\''s"}'
```

## Shapes

### Proof

Every member of [User](#user), and:

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | no | Is it? Default: `x`. |
| `hint` | text | no |  |
| `names` | list of text | no | At least 2 entries. |

### Role

It is: one of `a`, `b`.

### User

One person.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `id` | text | yes |  |
| `role` | [Role](#role) or `null` | no |  |

"#;

#[test]
fn a_route_is_written_with_its_parameters_answers_errors_example_and_shapes() {
    let page = people(operation(), json!({"body": {"code": "it's"}}));
    let from = page.find("## Routes").unwrap_or_default();
    assert_eq!(&page[from..], SECTION);
}

#[test]
fn a_public_or_deprecated_route_and_an_optional_body_say_so() {
    let mut op = operation();
    op["deprecated"] = json!(true);
    op["security"] = Value::Null;
    op["requestBody"]["required"] = json!(false);
    op["requestBody"]["description"] = json!("The proof");
    let page = people(op, json!({"body": {}, "note": "Read this."}));
    for line in [
        "**Deprecated**: it goes away in a later major version.\n\nNeeds no token.\n\n",
        "**Body** (`application/json`, may be left out): [Proof](#proof). The proof\n",
        "**Example**\n\nRead this.\n\n```sh\n",
    ] {
        assert!(page.contains(line), "{line}\nis not in\n{page}");
    }
    assert!(!page.contains("$TOKEN"), "{page}");
    let whole = people(operation(), json!({"body": {}}));
    assert!(!whole.contains("Deprecated") && !whole.contains("Needs no token"));
}

/// The lines of the example's command.
fn command(op: Value, example: Value) -> String {
    let page = people(op, example);
    let code = page.split("```sh\n").nth(1).unwrap_or_default();
    code.split("\n```").next().unwrap_or_default().to_string()
}

#[test]
fn an_example_sends_a_query_a_form_a_file_or_a_long_body() {
    let mut op = operation();
    op["security"] = Value::Null;
    let start = "curl -X PATCH https://cms.example.com/users/me \\\n  ";
    let me = |more: Value| {
        let mut example = json!({"path": {"id": "me"}});
        example
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        command(op.clone(), example)
    };
    assert_eq!(
        me(json!({"query": ["a=b c", "d=e"], "save": "x.csv"})),
        "curl -G -X PATCH https://cms.example.com/users/me \\\n  --data-urlencode 'a=b c' \\\n  --data-urlencode 'd=e' \\\n  -o x.csv"
    );
    assert_eq!(
        me(json!({"form": ["file=@photo.jpg"]})),
        format!("{start}-F 'file=@photo.jpg'")
    );
    let json = "-H 'Content-Type: application/json' \\\n  -d";
    assert_eq!(
        me(json!({"file": "model.json"})),
        format!("{start}{json} @model.json")
    );
    // `{"a":"…"}` is 8 characters longer than its text: 90 stay on one line, 91 do not.
    let (fits, long) = ("x".repeat(82), "x".repeat(83));
    assert_eq!(
        me(json!({"body": {"a": fits}})),
        format!("{start}{json} '{{\"a\":\"{fits}\"}}'")
    );
    assert_eq!(
        me(json!({"body": {"a": long}})),
        format!("{start}{json} '{{\n  \"a\": \"{long}\"\n}}'")
    );
}

#[test]
fn every_kind_of_schema_has_its_words() {
    let doc = doc(json!({}));
    let user = json!({"$ref": "#/components/schemas/User"});
    let users = json!({"type": "array", "items": user});
    let map = json!({"type": "object", "additionalProperties": {"type": "integer", "minimum": 0}});
    for (schema, said) in [
        (json!({}), "any value"),
        (json!({"type": "string", "format": "binary"}), "file"),
        (json!({"type": "string", "format": "date"}), "text (a date)"),
        (
            json!({"type": "string", "format": "date-time"}),
            "text (a date and time)",
        ),
        (json!({"type": "boolean"}), "`true` or `false`"),
        (json!({"type": "number"}), "number"),
        (
            json!({"type": ["integer", "null"]}),
            "whole number or `null`",
        ),
        (users, "list of [User](#user)"),
        (
            json!({"type": "array", "items": {"type": ["integer", "string"]}}),
            "list of (whole number or text)",
        ),
        (json!({"type": "object"}), "object"),
        (map, "object with any member (whole number)"),
        (
            json!({"oneOf": [{"type": "array", "items": {}}, {"type": "null"}]}),
            "list of any value; or `null`",
        ),
        (
            json!({"oneOf": [{"type": "null"}, {"type": "object", "properties": {"a": {}, "b": {}}}]}),
            "`null`; or object with `a` (any value), `b` (any value)",
        ),
        (json!({"enum": [1, "b"]}), "one of `1`, `b`"),
        (
            json!({"anyOf": [user, {"type": "object"}]}),
            "[User](#user) or object",
        ),
        (
            json!({"allOf": [user, {"type": "object"}]}),
            "[User](#user) and object",
        ),
        (
            json!({"$ref": "#/components/schemas/Problem"}),
            "[Problem](api.md#errors)",
        ),
    ] {
        assert_eq!(words::words(&doc, &schema), said, "{schema}");
    }
}

#[test]
fn a_description_loses_its_issue_numbers_and_code_links_only() {
    for (written, shown) in [
        ("One\n  line (issue #12).", "One line."),
        ("Off (#7), then on (issue #8); done", "Off, then on; done"),
        ("A list (of some, issue #9) here", "A list (of some) here"),
        ("A policy (or more, #9).", "A policy (or more)."),
        ("See [`User`]", "See `User`"),
        (
            "Colours as #rrggbb (or #123 for short)",
            "Colours as #rrggbb (or #123 for short)",
        ),
        ("Number #5) and (#x)", "Number #5) and (#x)"),
    ] {
        assert_eq!(words::line(written), shown);
    }
}

#[test]
fn the_bytes_of_a_file_are_named_by_their_types_and_no_errors_get_no_heading() {
    let mut op = operation();
    let content = json!({"image/png": {}, "image/webp": {}});
    op["responses"] = json!({"200": {"description": "The user", "content": content}});
    let page = people(op, json!({"body": {}}));
    let said = "* `200`: The user. Holds the bytes: `image/png`, `image/webp`\n\n**Example**\n";
    assert!(page.contains(said), "{page}");
}

#[test]
fn what_the_reference_lacks_is_named() {
    let whole = json!({"PATCH /users/{id}": {"body": {}}});
    assert_eq!(problems(&doc(operation()), &whole), Vec::<String>::new());
    for given in [json!({"form": []}), json!({"file": "x"})] {
        let examples = json!({"PATCH /users/{id}": given});
        assert_eq!(problems(&doc(operation()), &examples), Vec::<String>::new());
    }
    let mut op = operation();
    op["tags"] = json!(["ghosts"]);
    op["parameters"][0]["name"] = json!("ghost");
    let mut planted = doc(op);
    planted["paths"]["/users/{ghost}"] = planted["paths"]["/users/{id}"].take();
    planted["paths"]["/users/{id}"] = json!({"trace": {}});
    assert_eq!(
        problems(&planted, &json!({"GET /gone": {}})),
        vec![
            "PATCH /users/{ghost}: no part of the reference holds its tag",
            "PATCH /users/{ghost}: its body has no example",
            "PATCH /users/{ghost}: a parameter of its path has no example",
            "/users/{id}: the reference does not know `trace`",
            "GET /gone: an example of a route that is not there",
        ]
    );
}

#[test]
fn examples_that_cannot_be_read_are_an_error_that_names_the_file() {
    let read = read_examples(Path::new("no-such-folder"));
    assert!(read.is_err_and(|e| e.contains("auth.json")));
}
